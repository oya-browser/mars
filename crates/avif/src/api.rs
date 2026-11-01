/** The public decode surface: the Image type and the entry points that read the container, parse the AV1 headers and decode frames. */
use crate::container::{self, Picture};
use crate::error::{Error, Result};
use crate::frame::{FrameHeader, Parsed};
use crate::post;
use crate::stream;
use crate::tile;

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

/** Decode an AVIF file to RGBA. The container, both coded payloads and the AV1 headers are read and checked first; tile decoding is not built yet, so a valid file returns Unsupported after its headers check out. */
pub fn decode(bytes: &[u8]) -> Result<Image> {
    let picture = container::open(bytes)?;
    let payload = picture.payload(picture.primary)?;
    if let Some(alpha) = picture.alpha {
        picture.payload(alpha)?;
    }
    let headers = stream::parse_headers(&payload, &picture.av1c)?;
    match headers.frame {
        Parsed::ShowExisting(_) => Err(Error::Unsupported("show-existing frame")),
        Parsed::Frame(frame) => {
            check_frame_size(&frame, &picture)?;
            if picture.clap.is_some() {
                return Err(Error::Unsupported("clean aperture crop"));
            }
            let groups = stream::tile_groups(&payload, &frame)?;
            let mut state = tile::decode_frame(&headers.seq, &frame, &groups)?;
            let _filtered = post::filter(&headers.seq, &frame, &mut state);
            Err(Error::Unsupported("AV1 tile decoding"))
        }
    }
}

/** The frame must cover the picture the container declares; a mismatch means the item and its ispe disagree. */
fn check_frame_size(frame: &FrameHeader, picture: &Picture<'_>) -> Result<()> {
    if frame.size.upscaled_width == picture.width && frame.size.frame_height == picture.height {
        Ok(())
    } else {
        Err(Error::Malformed("frame size differs from ispe"))
    }
}
