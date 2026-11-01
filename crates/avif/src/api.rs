/** The public decode surface: the Image type and the entry points that read the container and decode AV1 frames. */
use crate::container;
use crate::error::{Error, Result};

/** A decoded picture: 8-bit RGBA, straight (not premultiplied) alpha, row-major, `width * height * 4` bytes. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/** The output width and height, read from the container alone; no coded samples are copied or decoded. */
pub fn dimensions(bytes: &[u8]) -> Result<(u32, u32)> {
    Ok(container::open(bytes)?.output_size())
}

/** Decode an AVIF file to RGBA. The container and both coded payloads are read first, so truncation is reported before any sample work; AV1 sample decoding is not built yet, so a valid file returns Unsupported. */
pub fn decode(bytes: &[u8]) -> Result<Image> {
    let picture = container::open(bytes)?;
    picture.payload(picture.primary)?;
    if let Some(alpha) = picture.alpha {
        picture.payload(alpha)?;
    }
    Err(Error::Unsupported("AV1 sample decoding"))
}
