pub const MAX_SCREENSHOT_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_SCREENSHOT_DIMENSION: u32 = 16_384;
pub const DEFAULT_ATTACHMENT_RETENTION_DAYS: u64 = 90;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const JPEG_SOI: &[u8; 2] = &[0xFF, 0xD8];
const WEBP_RIFF: &[u8; 4] = b"RIFF";
const WEBP_FOURCC: &[u8; 4] = b"WEBP";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenshotFormat {
    Png,
    Jpeg,
    Webp,
}

impl ScreenshotFormat {
    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }

    fn matches_mime(self, mime: &str) -> bool {
        let normalized = mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        match self {
            Self::Png => normalized == "image/png",
            Self::Jpeg => normalized == "image/jpeg",
            Self::Webp => normalized == "image/webp",
        }
    }

    fn matches_extension(self, extension: &str) -> bool {
        match self {
            Self::Png => extension.eq_ignore_ascii_case("png"),
            Self::Jpeg => extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg"),
            Self::Webp => extension.eq_ignore_ascii_case("webp"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidScreenshot {
    Empty,
    TooLarge,
    UnsupportedFormat,
    MismatchedContentType,
    MismatchedExtension,
    CorruptImage,
    InvalidDimensions,
}

#[derive(Debug, Clone)]
pub struct RawScreenshot {
    pub bytes: Vec<u8>,
    pub client_content_type: Option<String>,
    pub client_filename: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedScreenshot {
    pub bytes: Vec<u8>,
    pub format: ScreenshotFormat,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
}

impl ValidatedScreenshot {
    pub const fn content_type(&self) -> &'static str {
        self.format.content_type()
    }

    pub const fn extension(&self) -> &'static str {
        self.format.extension()
    }
}

impl RawScreenshot {
    pub fn validate(self) -> Result<ValidatedScreenshot, InvalidScreenshot> {
        if self.bytes.is_empty() {
            return Err(InvalidScreenshot::Empty);
        }
        if self.bytes.len() > MAX_SCREENSHOT_BYTES {
            return Err(InvalidScreenshot::TooLarge);
        }

        let format = detect_format(&self.bytes).ok_or(InvalidScreenshot::UnsupportedFormat)?;

        if let Some(client_mime) = self.client_content_type.as_deref()
            && !client_mime.trim().is_empty()
            && !format.matches_mime(client_mime)
        {
            return Err(InvalidScreenshot::MismatchedContentType);
        }

        if let Some(filename) = self.client_filename.as_deref()
            && let Some(extension) = filename_extension(filename)
            && !format.matches_extension(extension)
        {
            return Err(InvalidScreenshot::MismatchedExtension);
        }

        let (stripped, width, height) = match format {
            ScreenshotFormat::Png => strip_png_metadata(&self.bytes)?,
            ScreenshotFormat::Jpeg => strip_jpeg_metadata(&self.bytes)?,
            ScreenshotFormat::Webp => strip_webp_metadata(&self.bytes)?,
        };

        if width == 0 || height == 0 || width > MAX_SCREENSHOT_DIMENSION || height > MAX_SCREENSHOT_DIMENSION {
            return Err(InvalidScreenshot::InvalidDimensions);
        }

        let size_bytes = u64::try_from(stripped.len()).map_err(|_| InvalidScreenshot::TooLarge)?;
        if stripped.is_empty() || stripped.len() > MAX_SCREENSHOT_BYTES {
            return Err(InvalidScreenshot::TooLarge);
        }

        Ok(ValidatedScreenshot {
            bytes: stripped,
            format,
            size_bytes,
            width,
            height,
        })
    }
}

fn filename_extension(filename: &str) -> Option<&str> {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let (_, ext) = base.rsplit_once('.')?;
    (!ext.is_empty()).then_some(ext)
}

fn detect_format(bytes: &[u8]) -> Option<ScreenshotFormat> {
    if bytes.len() >= 8 && &bytes[..8] == PNG_SIGNATURE {
        return Some(ScreenshotFormat::Png);
    }
    if bytes.len() >= 3 && &bytes[..2] == JPEG_SOI && bytes[2] == 0xFF {
        return Some(ScreenshotFormat::Jpeg);
    }
    if bytes.len() >= 12 && &bytes[..4] == WEBP_RIFF && &bytes[8..12] == WEBP_FOURCC {
        return Some(ScreenshotFormat::Webp);
    }
    None
}

fn read_be_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_le_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_le_u24(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(3)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], 0]))
}

fn strip_png_metadata(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), InvalidScreenshot> {
    if bytes.len() < 8 || &bytes[..8] != PNG_SIGNATURE {
        return Err(InvalidScreenshot::CorruptImage);
    }

    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(PNG_SIGNATURE);

    let mut offset = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut saw_ihdr = false;
    let mut saw_idat = false;
    let mut saw_iend = false;

    while offset < bytes.len() {
        let length = read_be_u32(bytes, offset).ok_or(InvalidScreenshot::CorruptImage)? as usize;
        let chunk_type = bytes
            .get(
                offset.checked_add(4).ok_or(InvalidScreenshot::CorruptImage)?
                    ..offset.checked_add(8).ok_or(InvalidScreenshot::CorruptImage)?,
            )
            .ok_or(InvalidScreenshot::CorruptImage)?;
        let data_start = offset.checked_add(8).ok_or(InvalidScreenshot::CorruptImage)?;
        let data_end = data_start.checked_add(length).ok_or(InvalidScreenshot::CorruptImage)?;
        let chunk_end = data_end.checked_add(4).ok_or(InvalidScreenshot::CorruptImage)?;
        let full_chunk = bytes.get(offset..chunk_end).ok_or(InvalidScreenshot::CorruptImage)?;
        let data = bytes.get(data_start..data_end).ok_or(InvalidScreenshot::CorruptImage)?;

        if !saw_ihdr {
            if chunk_type != b"IHDR" || length != 13 {
                return Err(InvalidScreenshot::CorruptImage);
            }
            width = read_be_u32(data, 0).ok_or(InvalidScreenshot::CorruptImage)?;
            height = read_be_u32(data, 4).ok_or(InvalidScreenshot::CorruptImage)?;
            saw_ihdr = true;
            out.extend_from_slice(full_chunk);
            offset = chunk_end;
            continue;
        }

        if chunk_type == b"IDAT" {
            saw_idat = true;
        }

        let keep = matches!(
            chunk_type,
            b"IHDR" | b"PLTE" | b"IDAT" | b"IEND" | b"tRNS" | b"gAMA" | b"cHRM" | b"sRGB" | b"pHYs" | b"bKGD" | b"sBIT"
        );
        if keep {
            out.extend_from_slice(full_chunk);
        }

        offset = chunk_end;

        if chunk_type == b"IEND" {
            saw_iend = true;
            break;
        }
    }

    if !saw_ihdr || !saw_idat || !saw_iend {
        return Err(InvalidScreenshot::CorruptImage);
    }

    Ok((out, width, height))
}

fn is_jpeg_sof_marker(marker: u8) -> bool {
    matches!(
        marker,
        0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
    )
}

fn is_jpeg_metadata_marker(marker: u8) -> bool {
    // Strip APP1 (EXIF/XMP) through APP15 (IPTC/Adobe/etc.) and COM (comments).
    // Preserve APP0 (JFIF) for standard compatibility.
    matches!(marker, 0xE1..=0xEF | 0xFE)
}

fn read_next_jpeg_marker(bytes: &[u8], offset: &mut usize) -> Result<u8, InvalidScreenshot> {
    if *bytes.get(*offset).ok_or(InvalidScreenshot::CorruptImage)? != 0xFF {
        return Err(InvalidScreenshot::CorruptImage);
    }
    while *offset < bytes.len() && bytes[*offset] == 0xFF {
        *offset += 1;
    }
    let &marker = bytes.get(*offset).ok_or(InvalidScreenshot::CorruptImage)?;
    *offset += 1;
    Ok(marker)
}

fn parse_jpeg_sof_dimensions(segment_body: &[u8]) -> Result<(u32, u32), InvalidScreenshot> {
    if segment_body.len() < 7 {
        return Err(InvalidScreenshot::CorruptImage);
    }
    let height = u32::from(read_be_u16(segment_body, 3).ok_or(InvalidScreenshot::CorruptImage)?);
    let width = u32::from(read_be_u16(segment_body, 5).ok_or(InvalidScreenshot::CorruptImage)?);
    Ok((width, height))
}

fn copy_jpeg_entropy_scan(bytes: &[u8], offset: &mut usize, out: &mut Vec<u8>) -> Result<(), InvalidScreenshot> {
    // Copy entropy-coded scan data until the next non-stuffed, non-restart marker.
    let scan_start = *offset;
    while *offset < bytes.len() {
        if bytes[*offset] != 0xFF {
            *offset += 1;
            continue;
        }
        let &next = bytes.get(*offset + 1).ok_or(InvalidScreenshot::CorruptImage)?;
        if next == 0x00 || (0xD0..=0xD7).contains(&next) {
            *offset += 2;
            continue;
        }
        if next == 0xFF {
            *offset += 1;
            continue;
        }
        out.extend_from_slice(bytes.get(scan_start..*offset).ok_or(InvalidScreenshot::CorruptImage)?);
        return Ok(());
    }
    Err(InvalidScreenshot::CorruptImage)
}

fn strip_jpeg_metadata(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), InvalidScreenshot> {
    if bytes.len() < 4 || &bytes[..2] != JPEG_SOI {
        return Err(InvalidScreenshot::CorruptImage);
    }

    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(JPEG_SOI);

    let mut offset = 2usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut saw_sof = false;
    let mut saw_sos = false;
    let mut saw_eoi = false;

    while offset < bytes.len() {
        let marker = read_next_jpeg_marker(bytes, &mut offset)?;

        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, 0xD9]);
            saw_eoi = true;
            break;
        }

        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }

        let segment_len = read_be_u16(bytes, offset).ok_or(InvalidScreenshot::CorruptImage)? as usize;
        if segment_len < 2 {
            return Err(InvalidScreenshot::CorruptImage);
        }
        let segment_end = offset.checked_add(segment_len).ok_or(InvalidScreenshot::CorruptImage)?;
        let segment_body = bytes.get(offset..segment_end).ok_or(InvalidScreenshot::CorruptImage)?;

        if is_jpeg_sof_marker(marker) {
            (width, height) = parse_jpeg_sof_dimensions(segment_body)?;
            saw_sof = true;
        }

        if marker == 0xDA {
            saw_sos = true;
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(segment_body);
            offset = segment_end;
            copy_jpeg_entropy_scan(bytes, &mut offset, &mut out)?;
            continue;
        }

        if !is_jpeg_metadata_marker(marker) {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(segment_body);
        }

        offset = segment_end;
    }

    if !saw_sof || !saw_sos || !saw_eoi {
        return Err(InvalidScreenshot::CorruptImage);
    }

    Ok((out, width, height))
}

fn parse_webp_vp8_dimensions(payload: &[u8]) -> Result<(u32, u32), InvalidScreenshot> {
    // Lossy WebP bitstream: 3-byte frame tag + 3-byte start code 0x9D 0x01 0x2A + 2-byte width + 2-byte height.
    if payload.len() < 10 || payload[3] != 0x9D || payload[4] != 0x01 || payload[5] != 0x2A {
        return Err(InvalidScreenshot::CorruptImage);
    }
    let width = u32::from(u16::from_le_bytes([payload[6], payload[7]]) & 0x3FFF);
    let height = u32::from(u16::from_le_bytes([payload[8], payload[9]]) & 0x3FFF);
    Ok((width, height))
}

fn parse_webp_vp8l_dimensions(payload: &[u8]) -> Result<(u32, u32), InvalidScreenshot> {
    // Lossless WebP bitstream: signature byte 0x2F followed by 14-bit width-1 and 14-bit height-1.
    if payload.len() < 5 || payload[0] != 0x2F {
        return Err(InvalidScreenshot::CorruptImage);
    }
    let bits = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
    let width = (bits & 0x3FFF) + 1;
    let height = ((bits >> 14) & 0x3FFF) + 1;
    Ok((width, height))
}

fn sanitize_webp_vp8x(payload: &[u8], out: &mut Vec<u8>) -> Result<(u32, u32), InvalidScreenshot> {
    if payload.len() != 10 {
        return Err(InvalidScreenshot::CorruptImage);
    }
    let mut modified = [0u8; 10];
    modified.copy_from_slice(payload);
    // Clear EXIF (bit 3 = 0x08) and XMP (bit 2 = 0x04) flags.
    modified[0] &= !(0x08 | 0x04);
    let width = read_le_u24(&modified, 4).ok_or(InvalidScreenshot::CorruptImage)? + 1;
    let height = read_le_u24(&modified, 7).ok_or(InvalidScreenshot::CorruptImage)? + 1;
    out.extend_from_slice(b"VP8X");
    out.extend_from_slice(&10u32.to_le_bytes());
    out.extend_from_slice(&modified);
    Ok((width, height))
}

fn strip_webp_metadata(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), InvalidScreenshot> {
    if bytes.len() < 12 || &bytes[..4] != WEBP_RIFF || &bytes[8..12] != WEBP_FOURCC {
        return Err(InvalidScreenshot::CorruptImage);
    }

    let riff_size = read_le_u32(bytes, 4).ok_or(InvalidScreenshot::CorruptImage)? as usize;
    let expected_end = riff_size.checked_add(8).ok_or(InvalidScreenshot::CorruptImage)?;
    if expected_end > bytes.len() || expected_end < 20 {
        return Err(InvalidScreenshot::CorruptImage);
    }

    let mut out = Vec::with_capacity(expected_end);
    out.extend_from_slice(WEBP_RIFF);
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(WEBP_FOURCC);

    let mut offset = 12usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut saw_image_chunk = false;

    while offset < expected_end {
        let fourcc = bytes
            .get(offset..offset.checked_add(4).ok_or(InvalidScreenshot::CorruptImage)?)
            .ok_or(InvalidScreenshot::CorruptImage)?;
        let chunk_size = read_le_u32(bytes, offset + 4).ok_or(InvalidScreenshot::CorruptImage)? as usize;
        let payload_start = offset.checked_add(8).ok_or(InvalidScreenshot::CorruptImage)?;
        let payload_end = payload_start
            .checked_add(chunk_size)
            .ok_or(InvalidScreenshot::CorruptImage)?;
        let padded_end = payload_end
            .checked_add(chunk_size & 1)
            .ok_or(InvalidScreenshot::CorruptImage)?;
        if padded_end > expected_end {
            return Err(InvalidScreenshot::CorruptImage);
        }

        let payload = bytes
            .get(payload_start..payload_end)
            .ok_or(InvalidScreenshot::CorruptImage)?;
        let padded_chunk = bytes.get(offset..padded_end).ok_or(InvalidScreenshot::CorruptImage)?;

        match fourcc {
            b"VP8 " => {
                let (w, h) = parse_webp_vp8_dimensions(payload)?;
                if width == 0 && height == 0 {
                    (width, height) = (w, h);
                }
                saw_image_chunk = true;
                out.extend_from_slice(padded_chunk);
            }
            b"VP8L" => {
                let (w, h) = parse_webp_vp8l_dimensions(payload)?;
                if width == 0 && height == 0 {
                    (width, height) = (w, h);
                }
                saw_image_chunk = true;
                out.extend_from_slice(padded_chunk);
            }
            b"VP8X" => {
                (width, height) = sanitize_webp_vp8x(payload, &mut out)?;
            }
            b"EXIF" | b"XMP " => {
                // Strip EXIF and XMP metadata chunks.
            }
            _ => {
                if fourcc == b"ANMF" {
                    saw_image_chunk = true;
                }
                out.extend_from_slice(padded_chunk);
            }
        }

        offset = padded_end;
    }

    if !saw_image_chunk {
        return Err(InvalidScreenshot::CorruptImage);
    }

    let new_riff_size = u32::try_from(out.len().checked_sub(8).ok_or(InvalidScreenshot::CorruptImage)?)
        .map_err(|_| InvalidScreenshot::TooLarge)?;
    out[4..8].copy_from_slice(&new_riff_size.to_le_bytes());

    Ok((out, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_png_with_exif() -> Vec<u8> {
        let mut png = Vec::new();
        png.extend_from_slice(PNG_SIGNATURE);
        // IHDR: 2x3 image
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&2u32.to_be_bytes());
        ihdr.extend_from_slice(&3u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        push_png_chunk(&mut png, b"IHDR", &ihdr);
        // eXIf chunk (metadata to strip)
        push_png_chunk(&mut png, b"eXIf", b"Exif\x00\x00SENSITIVE-GPS-DATA");
        // tEXt chunk (metadata to strip)
        push_png_chunk(&mut png, b"tEXt", b"Author\x00SecretAuthor");
        // IDAT chunk
        push_png_chunk(
            &mut png,
            b"IDAT",
            &[0x78, 0x9C, 0x63, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01],
        );
        // IEND chunk
        push_png_chunk(&mut png, b"IEND", &[]);
        png
    }

    fn push_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0u8; 4]);
    }

    fn minimal_jpeg_with_exif() -> Vec<u8> {
        let mut jpeg = Vec::new();
        jpeg.extend_from_slice(&[0xFF, 0xD8]); // SOI
        // APP0 JFIF (kept)
        jpeg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00]);
        // APP1 EXIF (stripped)
        let exif = b"Exif\x00\x00GPS-LAT-LONG";
        jpeg.extend_from_slice(&[0xFF, 0xE1]);
        jpeg.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(exif);
        // COM comment (stripped)
        let comment = b"private comment";
        jpeg.extend_from_slice(&[0xFF, 0xFE]);
        jpeg.extend_from_slice(&((comment.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(comment);
        // SOF0: height=4, width=6
        jpeg.extend_from_slice(&[
            0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x04, 0x00, 0x06, 0x01, 0x01, 0x11, 0x00,
        ]);
        // SOS + entropy scan data (including stuffed 0xFF 0x00)
        jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
        jpeg.extend_from_slice(&[0xAA, 0xFF, 0x00, 0xBB]);
        // EOI
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        jpeg
    }

    fn minimal_webp_with_exif() -> Vec<u8> {
        let mut body = Vec::new();
        // VP8X: flags with EXIF (0x08) and XMP (0x04) set, canvas 10x20 (stored as w-1=9, h-1=19)
        body.extend_from_slice(b"VP8X");
        body.extend_from_slice(&10u32.to_le_bytes());
        body.extend_from_slice(&[0x08 | 0x04, 0, 0, 0, 9, 0, 0, 19, 0, 0]);
        // VP8L chunk (10x20)
        body.extend_from_slice(b"VP8L");
        body.extend_from_slice(&5u32.to_le_bytes());
        let bits = 9u32 | (19u32 << 14);
        body.push(0x2F);
        body.extend_from_slice(&bits.to_le_bytes());
        body.push(0); // pad to even length
        // EXIF chunk (stripped)
        let exif = b"Exif\x00\x00SECRET-LOCATION";
        body.extend_from_slice(b"EXIF");
        body.extend_from_slice(&(exif.len() as u32).to_le_bytes());
        body.extend_from_slice(exif);
        if exif.len() % 2 == 1 {
            body.push(0);
        }

        let mut webp = Vec::new();
        webp.extend_from_slice(b"RIFF");
        webp.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        webp.extend_from_slice(b"WEBP");
        webp.extend_from_slice(&body);
        webp
    }

    #[test]
    fn strips_png_exif_and_text_chunks() {
        let raw = RawScreenshot {
            bytes: minimal_png_with_exif(),
            client_content_type: Some("image/png".into()),
            client_filename: Some("broken-layout.png".into()),
        };
        let result = raw.validate();
        assert!(result.is_ok());
        if let Ok(validated) = result {
            assert_eq!(validated.content_type(), "image/png");
            assert_eq!(validated.width, 2);
            assert_eq!(validated.height, 3);
            assert!(!validated.bytes.windows(4).any(|w| w == b"eXIf" || w == b"tEXt"));
            assert!(!validated.bytes.windows(9).any(|w| w == b"SENSITIVE"));
        }
    }

    #[test]
    fn strips_jpeg_exif_and_comments_while_preserving_scan_data() {
        let raw = RawScreenshot {
            bytes: minimal_jpeg_with_exif(),
            client_content_type: Some("image/jpeg".into()),
            client_filename: Some("photo.jpeg".into()),
        };
        let result = raw.validate();
        assert!(result.is_ok());
        if let Ok(validated) = result {
            assert_eq!(validated.content_type(), "image/jpeg");
            assert_eq!(validated.width, 6);
            assert_eq!(validated.height, 4);
            assert!(!validated.bytes.windows(4).any(|w| w == b"Exif"));
            assert!(!validated.bytes.windows(7).any(|w| w == b"private"));
            assert!(validated.bytes.windows(4).any(|w| w == [0xAA, 0xFF, 0x00, 0xBB]));
            assert!(validated.bytes.ends_with(&[0xFF, 0xD9]));
        }
    }

    #[test]
    fn strips_webp_exif_chunk_and_clears_vp8x_flags() {
        let raw = RawScreenshot {
            bytes: minimal_webp_with_exif(),
            client_content_type: Some("image/webp".into()),
            client_filename: Some("capture.webp".into()),
        };
        let result = raw.validate();
        assert!(result.is_ok());
        if let Ok(validated) = result {
            assert_eq!(validated.content_type(), "image/webp");
            assert_eq!(validated.width, 10);
            assert_eq!(validated.height, 20);
            assert!(!validated.bytes.windows(4).any(|w| w == b"EXIF"));
            assert!(!validated.bytes.windows(6).any(|w| w == b"SECRET"));
            // VP8X flags byte is at offset 20 (12 header + 8 VP8X chunk header)
            assert_eq!(validated.bytes[20] & (0x08 | 0x04), 0);
        }
    }

    #[test]
    fn rejects_svg_oversized_and_spoofed_inputs() {
        let svg = RawScreenshot {
            bytes: b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>".to_vec(),
            client_content_type: Some("image/svg+xml".into()),
            client_filename: Some("evil.svg".into()),
        };
        assert_eq!(svg.validate(), Err(InvalidScreenshot::UnsupportedFormat));

        let spoofed_ext = RawScreenshot {
            bytes: minimal_png_with_exif(),
            client_content_type: Some("image/png".into()),
            client_filename: Some("evil.svg".into()),
        };
        assert_eq!(spoofed_ext.validate(), Err(InvalidScreenshot::MismatchedExtension));

        let spoofed_mime = RawScreenshot {
            bytes: minimal_png_with_exif(),
            client_content_type: Some("image/jpeg".into()),
            client_filename: Some("image.png".into()),
        };
        assert_eq!(spoofed_mime.validate(), Err(InvalidScreenshot::MismatchedContentType));

        let oversized = RawScreenshot {
            bytes: vec![0u8; MAX_SCREENSHOT_BYTES + 1],
            client_content_type: Some("image/png".into()),
            client_filename: Some("huge.png".into()),
        };
        assert_eq!(oversized.validate(), Err(InvalidScreenshot::TooLarge));
    }
}
