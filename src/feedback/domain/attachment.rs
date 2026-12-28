use std::path::Path;

pub const MAX_SCREENSHOT_BYTES: usize = 5 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 16_384;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const JPEG_SOI: [u8; 2] = [0xFF, 0xD8];
const JPEG_EOI: [u8; 2] = [0xFF, 0xD9];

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
    pub bytes: Vec<u8>,
}

impl SanitizedScreenshot {
    /// Validate size, declared MIME type, filename extension, magic bytes, and container structure,
    /// then strip EXIF/XMP/comment metadata before persistence.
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

        let stripped = match format {
            AllowedImageFormat::Png => strip_png_metadata(bytes)?,
            AllowedImageFormat::Jpeg => strip_jpeg_metadata(bytes)?,
            AllowedImageFormat::Webp => strip_webp_metadata(bytes)?,
        };

        if stripped.is_empty() || stripped.len() > MAX_SCREENSHOT_BYTES {
            return Err(AttachmentError::InvalidImage);
        }

        Ok(Self {
            format,
            bytes: stripped,
        })
    }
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

fn read_u32_be(bytes: &[u8]) -> Option<u32> {
    let array: [u8; 4] = bytes.try_into().ok()?;
    Some(u32::from_be_bytes(array))
}

fn read_u32_le(bytes: &[u8]) -> Option<u32> {
    let array: [u8; 4] = bytes.try_into().ok()?;
    Some(u32::from_le_bytes(array))
}

fn read_u16_be(bytes: &[u8]) -> Option<u16> {
    let array: [u8; 2] = bytes.try_into().ok()?;
    Some(u16::from_be_bytes(array))
}

fn strip_png_metadata(bytes: &[u8]) -> Result<Vec<u8>, AttachmentError> {
    if !bytes.starts_with(&PNG_SIGNATURE) {
        return Err(AttachmentError::InvalidImage);
    }

    let mut output = Vec::with_capacity(bytes.len());
    output.extend_from_slice(&PNG_SIGNATURE);

    let mut cursor = PNG_SIGNATURE.len();
    let mut saw_ihdr = false;
    let mut saw_idat = false;
    let mut saw_iend = false;

    while cursor < bytes.len() {
        let header_end = cursor.checked_add(8).ok_or(AttachmentError::InvalidImage)?;
        let header = bytes.get(cursor..header_end).ok_or(AttachmentError::InvalidImage)?;
        let length = read_u32_be(&header[0..4]).ok_or(AttachmentError::InvalidImage)? as usize;
        let chunk_type = &header[4..8];

        let data_start = header_end;
        let data_end = data_start.checked_add(length).ok_or(AttachmentError::InvalidImage)?;
        let chunk_end = data_end.checked_add(4).ok_or(AttachmentError::InvalidImage)?;
        let full_chunk = bytes.get(cursor..chunk_end).ok_or(AttachmentError::InvalidImage)?;
        let data = bytes.get(data_start..data_end).ok_or(AttachmentError::InvalidImage)?;

        if !saw_ihdr {
            if chunk_type != b"IHDR" || length != 13 {
                return Err(AttachmentError::InvalidImage);
            }
            let width = read_u32_be(&data[0..4]).ok_or(AttachmentError::InvalidImage)?;
            let height = read_u32_be(&data[4..8]).ok_or(AttachmentError::InvalidImage)?;
            if width == 0 || height == 0 || width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
                return Err(AttachmentError::InvalidImage);
            }
            saw_ihdr = true;
        }

        if chunk_type == b"IDAT" {
            saw_idat = true;
        }

        let is_metadata = matches!(chunk_type, b"eXIf" | b"tEXt" | b"zTXt" | b"iTXt" | b"tIME");
        if !is_metadata {
            output.extend_from_slice(full_chunk);
        }

        cursor = chunk_end;

        if chunk_type == b"IEND" {
            if length != 0 {
                return Err(AttachmentError::InvalidImage);
            }
            saw_iend = true;
            break;
        }
    }

    if !saw_ihdr || !saw_idat || !saw_iend {
        return Err(AttachmentError::InvalidImage);
    }

    Ok(output)
}

fn is_jpeg_sof_marker(marker: u8) -> bool {
    matches!(
        marker,
        0xC0 | 0xC1 | 0xC2 | 0xC3 | 0xC5 | 0xC6 | 0xC7 | 0xC9 | 0xCA | 0xCB | 0xCD | 0xCE | 0xCF
    )
}

fn read_jpeg_marker(bytes: &[u8], cursor: &mut usize) -> Result<u8, AttachmentError> {
    if bytes.get(*cursor) != Some(&0xFF) {
        return Err(AttachmentError::InvalidImage);
    }
    while bytes.get(*cursor) == Some(&0xFF) {
        *cursor += 1;
    }
    let marker = *bytes.get(*cursor).ok_or(AttachmentError::InvalidImage)?;
    *cursor += 1;
    Ok(marker)
}

fn validate_jpeg_sof_dimensions(segment_body: &[u8]) -> Result<(), AttachmentError> {
    if segment_body.len() < 7 {
        return Err(AttachmentError::InvalidImage);
    }
    let height = u32::from(read_u16_be(&segment_body[3..5]).ok_or(AttachmentError::InvalidImage)?);
    let width = u32::from(read_u16_be(&segment_body[5..7]).ok_or(AttachmentError::InvalidImage)?);
    if width == 0 || height == 0 || width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(AttachmentError::InvalidImage);
    }
    Ok(())
}

fn advance_jpeg_entropy_scan(bytes: &[u8], mut cursor: usize) -> Result<usize, AttachmentError> {
    while cursor < bytes.len() {
        if bytes[cursor] != 0xFF {
            cursor += 1;
            continue;
        }
        let next = *bytes.get(cursor + 1).ok_or(AttachmentError::InvalidImage)?;
        if next == 0x00 || (0xD0..=0xD7).contains(&next) {
            cursor += 2;
        } else if next == 0xFF {
            cursor += 1;
        } else {
            break;
        }
    }
    Ok(cursor)
}

fn strip_jpeg_metadata(bytes: &[u8]) -> Result<Vec<u8>, AttachmentError> {
    if bytes.len() < 4 || bytes[0..2] != JPEG_SOI {
        return Err(AttachmentError::InvalidImage);
    }

    let mut output = Vec::with_capacity(bytes.len());
    output.extend_from_slice(&JPEG_SOI);

    let mut cursor = 2usize;
    let mut saw_sof = false;
    let mut saw_sos = false;

    while cursor < bytes.len() {
        let marker = read_jpeg_marker(bytes, &mut cursor)?;

        if marker == 0xD9 {
            output.extend_from_slice(&JPEG_EOI);
            break;
        }

        // Standalone markers without length payload.
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            output.push(0xFF);
            output.push(marker);
            continue;
        }

        let len_end = cursor.checked_add(2).ok_or(AttachmentError::InvalidImage)?;
        let len_bytes = bytes.get(cursor..len_end).ok_or(AttachmentError::InvalidImage)?;
        let segment_len = usize::from(read_u16_be(len_bytes).ok_or(AttachmentError::InvalidImage)?);
        if segment_len < 2 {
            return Err(AttachmentError::InvalidImage);
        }

        let seg_end = cursor.checked_add(segment_len).ok_or(AttachmentError::InvalidImage)?;
        let segment_body = bytes.get(cursor..seg_end).ok_or(AttachmentError::InvalidImage)?;

        if is_jpeg_sof_marker(marker) {
            validate_jpeg_sof_dimensions(segment_body)?;
            saw_sof = true;
        }

        // Strip APP1 (EXIF/XMP), APP13 (IPTC/Photoshop), and COM (comments).
        if !matches!(marker, 0xE1 | 0xED | 0xFE) {
            output.push(0xFF);
            output.push(marker);
            output.extend_from_slice(segment_body);
        }

        cursor = seg_end;

        if marker == 0xDA {
            saw_sos = true;
            let scan_start = cursor;
            cursor = advance_jpeg_entropy_scan(bytes, cursor)?;
            output.extend_from_slice(bytes.get(scan_start..cursor).ok_or(AttachmentError::InvalidImage)?);
        }
    }

    if !saw_sof || !saw_sos {
        return Err(AttachmentError::InvalidImage);
    }

    if !output.ends_with(&JPEG_EOI) {
        output.extend_from_slice(&JPEG_EOI);
    }

    Ok(output)
}

fn strip_webp_metadata(bytes: &[u8]) -> Result<Vec<u8>, AttachmentError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err(AttachmentError::InvalidImage);
    }

    let declared_size = read_u32_le(&bytes[4..8]).ok_or(AttachmentError::InvalidImage)? as usize;
    let expected_total = declared_size.checked_add(8).ok_or(AttachmentError::InvalidImage)?;
    if expected_total > bytes.len() || expected_total < 20 {
        return Err(AttachmentError::InvalidImage);
    }

    let mut payload = Vec::with_capacity(expected_total);
    let mut cursor = 12usize;
    let mut saw_image_chunk = false;

    while cursor < expected_total {
        let header_end = cursor.checked_add(8).ok_or(AttachmentError::InvalidImage)?;
        let header = bytes.get(cursor..header_end).ok_or(AttachmentError::InvalidImage)?;
        let fourcc = &header[0..4];
        let chunk_size = read_u32_le(&header[4..8]).ok_or(AttachmentError::InvalidImage)? as usize;
        let data_end = header_end
            .checked_add(chunk_size)
            .ok_or(AttachmentError::InvalidImage)?;
        let padded_end = data_end
            .checked_add(chunk_size & 1)
            .ok_or(AttachmentError::InvalidImage)?;
        if padded_end > expected_total {
            return Err(AttachmentError::InvalidImage);
        }

        let chunk_data = bytes.get(header_end..data_end).ok_or(AttachmentError::InvalidImage)?;

        if matches!(fourcc, b"VP8 " | b"VP8L" | b"ANMF") {
            saw_image_chunk = true;
        }

        // Strip EXIF and XMP metadata chunks.
        if matches!(fourcc, b"EXIF" | b"XMP ") {
            cursor = padded_end;
            continue;
        }

        payload.extend_from_slice(fourcc);
        payload.extend_from_slice(&header[4..8]);
        if fourcc == b"VP8X" {
            if chunk_data.len() != 10 {
                return Err(AttachmentError::InvalidImage);
            }
            let mut vp8x = [0u8; 10];
            vp8x.copy_from_slice(chunk_data);
            // Clear EXIF (bit 3 = 0x08) and XMP (bit 2 = 0x04) feature flags.
            vp8x[0] &= !(0x08 | 0x04);
            payload.extend_from_slice(&vp8x);
        } else {
            payload.extend_from_slice(chunk_data);
        }

        if chunk_size & 1 == 1 {
            payload.push(0);
        }

        cursor = padded_end;
    }

    if !saw_image_chunk {
        return Err(AttachmentError::InvalidImage);
    }

    let riff_size = u32::try_from(4usize.checked_add(payload.len()).ok_or(AttachmentError::InvalidImage)?)
        .map_err(|_| AttachmentError::InvalidImage)?;

    let mut output = Vec::with_capacity(12 + payload.len());
    output.extend_from_slice(b"RIFF");
    output.extend_from_slice(&riff_size.to_le_bytes());
    output.extend_from_slice(b"WEBP");
    output.extend_from_slice(&payload);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_chunk(chunk_type: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(chunk_type);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0u8; 4]);
        out
    }

    fn sample_png_with_exif() -> Vec<u8> {
        let mut bytes = PNG_SIGNATURE.to_vec();
        // 1x1 RGB PNG IHDR
        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&1u32.to_be_bytes());
        ihdr[4..8].copy_from_slice(&1u32.to_be_bytes());
        ihdr[8] = 8;
        ihdr[9] = 2;
        bytes.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
        bytes.extend_from_slice(&png_chunk(b"eXIf", b"Exif\0\0GPS_SECRET_LOCATION"));
        bytes.extend_from_slice(&png_chunk(b"tEXt", b"Comment\0PrivateNote"));
        bytes.extend_from_slice(&png_chunk(
            b"IDAT",
            &[0x78, 0x9C, 0x63, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01],
        ));
        bytes.extend_from_slice(&png_chunk(b"IEND", &[]));
        bytes
    }

    fn sample_jpeg_with_exif() -> Vec<u8> {
        let mut bytes = JPEG_SOI.to_vec();
        // APP1 EXIF segment
        let exif = b"Exif\0\0CameraGPSData";
        bytes.extend_from_slice(&[0xFF, 0xE1]);
        bytes.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(exif);
        // COM segment
        let comment = b"Secret comment";
        bytes.extend_from_slice(&[0xFF, 0xFE]);
        bytes.extend_from_slice(&((comment.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(comment);
        // SOF0 (1x1)
        bytes.extend_from_slice(&[
            0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00,
        ]);
        // SOS + minimal scan + EOI
        bytes.extend_from_slice(&[
            0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x00, 0xFF, 0xD9,
        ]);
        bytes
    }

    fn sample_webp_with_exif() -> Vec<u8> {
        let mut chunks = Vec::new();
        // VP8X with EXIF (0x08) and XMP (0x04) bits set
        chunks.extend_from_slice(b"VP8X");
        chunks.extend_from_slice(&10u32.to_le_bytes());
        chunks.extend_from_slice(&[0x0C, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        // Minimal VP8L chunk
        chunks.extend_from_slice(b"VP8L");
        chunks.extend_from_slice(&5u32.to_le_bytes());
        chunks.extend_from_slice(&[0x2F, 0x00, 0x00, 0x00, 0x00, 0x00]);
        // EXIF chunk (odd length 9 -> padded to 10)
        let exif = b"GPS_EXIF!";
        chunks.extend_from_slice(b"EXIF");
        chunks.extend_from_slice(&(exif.len() as u32).to_le_bytes());
        chunks.extend_from_slice(exif);
        chunks.push(0);

        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&((4 + chunks.len()) as u32).to_le_bytes());
        bytes.extend_from_slice(b"WEBP");
        bytes.extend_from_slice(&chunks);
        bytes
    }

    #[test]
    fn strips_png_exif_and_text_chunks() {
        let input = sample_png_with_exif();
        let sanitized = SanitizedScreenshot::validate_and_strip(&input, Some("image/png"), Some("bug.png"));
        assert!(sanitized.is_ok());
        if let Ok(result) = sanitized {
            assert_eq!(result.format, AllowedImageFormat::Png);
            assert!(!result.bytes.windows(4).any(|w| w == b"eXIf" || w == b"tEXt"));
            assert!(!result.bytes.windows(10).any(|w| w == b"GPS_SECRET"));
            assert!(result.bytes.windows(4).any(|w| w == b"IHDR"));
            assert!(result.bytes.windows(4).any(|w| w == b"IDAT"));
            assert!(result.bytes.windows(4).any(|w| w == b"IEND"));
        }
    }

    #[test]
    fn strips_jpeg_exif_and_comment_segments() {
        let input = sample_jpeg_with_exif();
        let sanitized = SanitizedScreenshot::validate_and_strip(&input, Some("image/jpeg"), Some("bug.jpg"));
        assert!(sanitized.is_ok());
        if let Ok(result) = sanitized {
            assert_eq!(result.format, AllowedImageFormat::Jpeg);
            assert!(!result.bytes.windows(9).any(|w| w == b"CameraGPS"));
            assert!(!result.bytes.windows(14).any(|w| w == b"Secret comment"));
            assert!(result.bytes.starts_with(&JPEG_SOI));
            assert!(result.bytes.ends_with(&JPEG_EOI));
        }
    }

    #[test]
    fn strips_webp_exif_chunk_and_clears_vp8x_flags() {
        let input = sample_webp_with_exif();
        let sanitized = SanitizedScreenshot::validate_and_strip(&input, Some("image/webp"), Some("bug.webp"));
        assert!(sanitized.is_ok());
        if let Ok(result) = sanitized {
            assert_eq!(result.format, AllowedImageFormat::Webp);
            assert!(!result.bytes.windows(4).any(|w| w == b"EXIF"));
            assert!(!result.bytes.windows(8).any(|w| w == b"GPS_EXIF"));
            // VP8X flags byte is at offset 12 (RIFF+size+WEBP) + 8 (VP8X+size) = 20
            assert_eq!(result.bytes[20] & 0x0C, 0);
            let declared = read_u32_le(&result.bytes[4..8]);
            assert_eq!(declared, Some((result.bytes.len() - 8) as u32));
        }
    }

    #[test]
    fn rejects_svg_spoofed_extensions_and_oversized_files() {
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>";
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(svg, Some("image/svg+xml"), Some("xss.svg")),
            Err(AttachmentError::UnsupportedType)
        );

        let png = sample_png_with_exif();
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(&png, Some("image/jpeg"), Some("bug.png")),
            Err(AttachmentError::SpoofedType)
        );
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(&png, Some("image/png"), Some("bug.jpg")),
            Err(AttachmentError::SpoofedType)
        );
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(&png, Some("image/png"), Some("bug.svg")),
            Err(AttachmentError::SpoofedType)
        );

        let oversized = vec![0u8; MAX_SCREENSHOT_BYTES + 1];
        assert_eq!(
            SanitizedScreenshot::validate_and_strip(&oversized, Some("image/png"), Some("big.png")),
            Err(AttachmentError::TooLarge)
        );
    }
}
