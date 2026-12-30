use std::io::{self, Cursor, Write};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{DynamicImage, ImageEncoder, ImageFormat, ImageReader, Limits};

pub const MAX_SCREENSHOT_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_IMAGE_DIMENSION: u32 = 8_192;
pub const MAX_TOTAL_PIXELS: u64 = 16_777_216;
pub const MAX_DECODE_ALLOC_BYTES: u64 = 64 * 1024 * 1024;
const JPEG_REENCODE_QUALITY: u8 = 85;

struct BoundedVecWriter {
    buf: Vec<u8>,
    limit: usize,
    exceeded: bool,
}

impl BoundedVecWriter {
    fn new(limit: usize) -> Self {
        Self {
            buf: Vec::new(),
            limit,
            exceeded: false,
        }
    }

    fn into_vec(self) -> Vec<u8> {
        self.buf
    }
}

impl Write for BoundedVecWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let remaining = self.limit.saturating_sub(self.buf.len());
        if data.len() > remaining {
            self.exceeded = true;
            return Err(io::Error::other("encoded screenshot exceeds maximum byte budget"));
        }
        let needed = data.len();
        if self.buf.capacity() < self.buf.len() + needed {
            // Grow conservatively and never allocate past `self.limit`.
            let target_cap = self.buf.len().saturating_add(needed).min(self.limit);
            let grow_by = target_cap.saturating_sub(self.buf.len());
            self.buf.try_reserve_exact(grow_by).map_err(|_| {
                self.exceeded = true;
                io::Error::other("encoded screenshot allocation budget exceeded")
            })?;
        }
        self.buf.extend_from_slice(data);
        Ok(needed)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowedImageFormat {
    Png,
    Jpeg,
    Webp,
}

impl AllowedImageFormat {
    #[must_use]
    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }

    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }

    const fn image_format(self) -> ImageFormat {
        match self {
            Self::Png => ImageFormat::Png,
            Self::Jpeg => ImageFormat::Jpeg,
            Self::Webp => ImageFormat::WebP,
        }
    }

    fn matches_client_mime(self, mime: &str) -> bool {
        let normalized = mime.split(';').next().unwrap_or(mime).trim().to_ascii_lowercase();
        if normalized.is_empty() || normalized == "application/octet-stream" {
            return true;
        }
        normalized == self.mime_type()
    }

    fn matches_extension(self, extension: &str) -> bool {
        match self {
            Self::Png => extension.eq_ignore_ascii_case("png"),
            Self::Jpeg => extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg"),
            Self::Webp => extension.eq_ignore_ascii_case("webp"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentError {
    Empty,
    TooLarge,
    UnsupportedType,
    SpoofedType,
    InvalidImage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizedScreenshot {
    pub format: AllowedImageFormat,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

impl SanitizedScreenshot {
    /// Validate size, declared MIME type, filename extension, magic bytes, and pre-decode
    /// dimension/pixel/allocation limits, then decode and re-encode pixels cleanly so all
    /// EXIF/XMP/IPTC/comment metadata is stripped, and verify the re-encoded output.
    pub fn validate_and_strip(
        bytes: &[u8],
        client_mime: Option<&str>,
        client_filename: Option<&str>,
    ) -> Result<Self, AttachmentError> {
        if bytes.is_empty() {
            return Err(AttachmentError::Empty);
        }
        if bytes.len() > MAX_SCREENSHOT_BYTES {
            return Err(AttachmentError::TooLarge);
        }

        let format = sniff_format(bytes).ok_or(AttachmentError::UnsupportedType)?;
        verify_client_metadata(format, client_mime, client_filename)?;

        let limits = decoder_limits();
        let (width, height) = read_and_validate_dimensions(bytes, format, &limits)?;
        let decoded = decode_image(bytes, format, &limits, width, height)?;
        let reencoded = reencode_without_metadata(&decoded, format)?;
        verify_reencoded_output(&reencoded, format, width, height, &limits)?;

        Ok(Self {
            format,
            width,
            height,
            bytes: reencoded,
        })
    }
}

fn verify_client_metadata(
    format: AllowedImageFormat,
    client_mime: Option<&str>,
    client_filename: Option<&str>,
) -> Result<(), AttachmentError> {
    if let Some(mime) = client_mime
        && !format.matches_client_mime(mime)
    {
        return Err(AttachmentError::SpoofedType);
    }

    if let Some(filename) = client_filename
        && let Some(ext) = Path::new(filename).extension().and_then(std::ffi::OsStr::to_str)
        && !ext.is_empty()
        && !format.matches_extension(ext)
    {
        return Err(AttachmentError::SpoofedType);
    }

    Ok(())
}

fn decoder_limits() -> Limits {
    let mut limits = Limits::no_limits();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    limits
}

fn read_and_validate_dimensions(
    bytes: &[u8],
    format: AllowedImageFormat,
    limits: &Limits,
) -> Result<(u32, u32), AttachmentError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format.image_format());
    reader.limits(limits.clone());
    let (width, height) = reader.into_dimensions().map_err(|_| AttachmentError::InvalidImage)?;

    if width == 0 || height == 0 || width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(AttachmentError::InvalidImage);
    }

    let total_pixels = u64::from(width).saturating_mul(u64::from(height));
    if total_pixels > MAX_TOTAL_PIXELS || total_pixels.saturating_mul(4) > MAX_DECODE_ALLOC_BYTES {
        return Err(AttachmentError::InvalidImage);
    }

    Ok((width, height))
}

fn decode_image(
    bytes: &[u8],
    format: AllowedImageFormat,
    limits: &Limits,
    expected_width: u32,
    expected_height: u32,
) -> Result<DynamicImage, AttachmentError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format.image_format());
    reader.limits(limits.clone());
    let decoded = reader.decode().map_err(|_| AttachmentError::InvalidImage)?;
    if decoded.width() != expected_width || decoded.height() != expected_height {
        return Err(AttachmentError::InvalidImage);
    }
    Ok(decoded)
}

fn reencode_without_metadata_with_limit(
    image: &DynamicImage,
    format: AllowedImageFormat,
    max_bytes: usize,
) -> Result<Vec<u8>, AttachmentError> {
    let mut writer = BoundedVecWriter::new(max_bytes);
    let encode_result = match format {
        AllowedImageFormat::Png => {
            let rgba = image.to_rgba8();
            let encoder = PngEncoder::new(&mut writer);
            encoder.write_image(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
        }
        AllowedImageFormat::Jpeg => {
            let rgb = image.to_rgb8();
            let mut encoder = JpegEncoder::new_with_quality(&mut writer, JPEG_REENCODE_QUALITY);
            encoder.encode_image(&rgb)
        }
        AllowedImageFormat::Webp => {
            let rgba = image.to_rgba8();
            let encoder = WebPEncoder::new_lossless(&mut writer);
            encoder.encode(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
        }
    };

    if encode_result.is_err() {
        return Err(if writer.exceeded {
            AttachmentError::TooLarge
        } else {
            AttachmentError::InvalidImage
        });
    }

    let output = writer.into_vec();
    if output.is_empty() {
        return Err(AttachmentError::InvalidImage);
    }
    if output.len() > max_bytes {
        return Err(AttachmentError::TooLarge);
    }

    Ok(output)
}

fn reencode_without_metadata(image: &DynamicImage, format: AllowedImageFormat) -> Result<Vec<u8>, AttachmentError> {
    reencode_without_metadata_with_limit(image, format, MAX_SCREENSHOT_BYTES)
}

fn verify_reencoded_output(
    bytes: &[u8],
    format: AllowedImageFormat,
    expected_width: u32,
    expected_height: u32,
    limits: &Limits,
) -> Result<(), AttachmentError> {
    if sniff_format(bytes) != Some(format) {
        return Err(AttachmentError::InvalidImage);
    }

    let (width, height) = read_and_validate_dimensions(bytes, format, limits)?;
    if width != expected_width || height != expected_height {
        return Err(AttachmentError::InvalidImage);
    }

    Ok(())
}

fn sniff_format(bytes: &[u8]) -> Option<AllowedImageFormat> {
    if bytes.starts_with(&PNG_SIGNATURE) {
        return Some(AllowedImageFormat::Png);
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some(AllowedImageFormat::Jpeg);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(AllowedImageFormat::Webp);
    }
    None
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{ImageBuffer, ImageFormat, Rgba};

    use super::*;

    fn crc32(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &byte in chunk_type.iter().chain(data.iter()) {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                if crc & 1 != 0 {
                    crc = (crc >> 1) ^ 0xEDB8_8320;
                } else {
                    crc >>= 1;
                }
            }
        }
        !crc
    }

    fn png_chunk(chunk_type: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + data.len());
        let len = u32::try_from(data.len()).unwrap_or(0);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(chunk_type);
        out.extend_from_slice(data);
        out.extend_from_slice(&crc32(chunk_type, data).to_be_bytes());
        out
    }

    fn real_png_with_metadata() -> Vec<u8> {
        let img = ImageBuffer::from_pixel(4, 3, Rgba([12u8, 34, 56, 255]));
        let mut base = Vec::new();
        assert!(
            DynamicImage::ImageRgba8(img)
                .write_to(&mut Cursor::new(&mut base), ImageFormat::Png)
                .is_ok()
        );
        // Inject valid-CRC tEXt and eXIf chunks right after IHDR (byte offset 8 + 25 = 33).
        let ihdr_end = 8 + 12 + 13;
        let mut out = Vec::new();
        out.extend_from_slice(&base[..ihdr_end]);
        out.extend_from_slice(&png_chunk(b"tEXt", b"Comment\0GPS=secret-location"));
        out.extend_from_slice(&png_chunk(b"eXIf", b"Exif\0\0CAMERA-SECRET"));
        out.extend_from_slice(&base[ihdr_end..]);
        out
    }

    fn real_jpeg_with_exif() -> Vec<u8> {
        let img = ImageBuffer::from_pixel(4, 3, image::Rgb([100u8, 150, 200]));
        let mut base = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut base, 90);
        assert!(encoder.encode_image(&img).is_ok());

        let exif_payload = b"Exif\0\0GPS-SECRET-COORDS";
        let app1_len = u16::try_from(exif_payload.len() + 2).unwrap_or(2);
        let mut out = Vec::new();
        out.extend_from_slice(&base[..2]); // SOI
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&app1_len.to_be_bytes());
        out.extend_from_slice(exif_payload);
        out.extend_from_slice(&base[2..]);
        out
    }

    fn real_webp_with_exif() -> Vec<u8> {
        let img = ImageBuffer::from_pixel(4, 3, Rgba([20u8, 40, 60, 255]));
        let mut base = Vec::new();
        assert!(
            DynamicImage::ImageRgba8(img)
                .write_to(&mut Cursor::new(&mut base), ImageFormat::WebP)
                .is_ok()
        );
        // Wrap the VP8L payload in an extended VP8X container with an EXIF chunk.
        let vp8l_chunk = &base[12..];
        let mut body = Vec::new();
        body.extend_from_slice(b"WEBP");
        body.extend_from_slice(b"VP8X");
        body.extend_from_slice(&10u32.to_le_bytes());
        // Flags: EXIF bit (0x08) | alpha bit (0x10), canvas width-1 = 3, height-1 = 2.
        body.extend_from_slice(&[0x18, 0, 0, 0, 3, 0, 0, 2, 0, 0]);
        body.extend_from_slice(vp8l_chunk);
        if !vp8l_chunk.len().is_multiple_of(2) {
            body.push(0);
        }
        let exif = b"Exif\0\0SECRET-CAMERA-MODEL";
        body.extend_from_slice(b"EXIF");
        let exif_len = u32::try_from(exif.len()).unwrap_or(0);
        body.extend_from_slice(&exif_len.to_le_bytes());
        body.extend_from_slice(exif);
        if !exif.len().is_multiple_of(2) {
            body.push(0);
        }

        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        let riff_len = u32::try_from(body.len()).unwrap_or(0);
        out.extend_from_slice(&riff_len.to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn reencodes_png_and_strips_metadata_chunks() {
        let raw = real_png_with_metadata();
        let sanitized = SanitizedScreenshot::validate_and_strip(&raw, Some("image/png"), Some("bug.png"));
        assert!(sanitized.is_ok());
        if let Ok(sanitized) = sanitized {
            assert_eq!(sanitized.format, AllowedImageFormat::Png);
            assert_eq!((sanitized.width, sanitized.height), (4, 3));
            assert!(!sanitized.bytes.windows(4).any(|w| w == b"tEXt" || w == b"eXIf"));
            assert!(!sanitized.bytes.windows(6).any(|w| w == b"SECRET"));
        }
    }

    #[test]
    fn reencodes_jpeg_and_strips_exif() {
        let raw = real_jpeg_with_exif();
        let sanitized = SanitizedScreenshot::validate_and_strip(&raw, Some("image/jpeg"), Some("bug.jpg"));
        assert!(sanitized.is_ok());
        if let Ok(sanitized) = sanitized {
            assert_eq!(sanitized.format, AllowedImageFormat::Jpeg);
            assert_eq!((sanitized.width, sanitized.height), (4, 3));
            assert!(!sanitized.bytes.windows(4).any(|w| w == b"Exif"));
            assert!(!sanitized.bytes.windows(10).any(|w| w == b"GPS-SECRET"));
        }
    }

    #[test]
    fn reencodes_webp_and_strips_exif() {
        let raw = real_webp_with_exif();
        let sanitized = SanitizedScreenshot::validate_and_strip(&raw, Some("image/webp"), Some("bug.webp"));
        assert!(sanitized.is_ok());
        if let Ok(sanitized) = sanitized {
            assert_eq!(sanitized.format, AllowedImageFormat::Webp);
            assert_eq!((sanitized.width, sanitized.height), (4, 3));
            assert!(!sanitized.bytes.windows(4).any(|w| w == b"EXIF"));
            assert!(!sanitized.bytes.windows(6).any(|w| w == b"SECRET"));
        }
    }

    #[test]
    fn rejects_svg_spoofed_extension_oversized_and_pixel_bomb() {
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(
                b"<svg xmlns='http://www.w3.org/2000/svg'></svg>",
                Some("image/svg+xml"),
                Some("xss.svg")
            ),
            Err(AttachmentError::UnsupportedType)
        );

        let png = real_png_with_metadata();
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(&png, Some("image/png"), Some("spoofed.jpg")),
            Err(AttachmentError::SpoofedType)
        );

        let huge = vec![0u8; MAX_SCREENSHOT_BYTES + 1];
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(&huge, Some("image/png"), Some("huge.png")),
            Err(AttachmentError::TooLarge)
        );

        // PNG header declaring 6000x6000 (36 MP > 16 MP limit) is rejected BEFORE decode.
        let mut bomb = Vec::from(PNG_SIGNATURE);
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&6_000u32.to_be_bytes());
        ihdr.extend_from_slice(&6_000u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        bomb.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
        bomb.extend_from_slice(&png_chunk(b"IEND", &[]));
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(&bomb, Some("image/png"), Some("bomb.png")),
            Err(AttachmentError::InvalidImage)
        );
    }

    #[test]
    fn bounded_writer_and_reencoder_fail_fast_without_exceeding_byte_budget() {
        let mut writer = BoundedVecWriter::new(16);
        assert!(writer.write_all(&[1u8; 10]).is_ok());
        assert_eq!(writer.buf.len(), 10);
        assert!(writer.buf.capacity() <= 16);
        assert!(writer.write_all(&[2u8; 7]).is_err());
        assert!(writer.exceeded);
        assert!(writer.buf.len() <= 16);
        assert!(writer.buf.capacity() <= 16);

        // Deterministic 64x64 gradient image whose PNG/JPEG/WebP re-encode exceeds a 64-byte budget.
        let img = ImageBuffer::from_fn(64, 64, |x, y| {
            let r = u8::try_from((x * 7 + y * 13) % 256).unwrap_or(0);
            let g = u8::try_from((x * 11 + y * 3) % 256).unwrap_or(0);
            let b = u8::try_from((x * 5 + y * 17) % 256).unwrap_or(0);
            Rgba([r, g, b, 255])
        });
        let dynamic = DynamicImage::ImageRgba8(img);
        for format in [
            AllowedImageFormat::Png,
            AllowedImageFormat::Jpeg,
            AllowedImageFormat::Webp,
        ] {
            assert_eq!(
                reencode_without_metadata_with_limit(&dynamic, format, 64),
                Err(AttachmentError::TooLarge)
            );
        }
    }
}
