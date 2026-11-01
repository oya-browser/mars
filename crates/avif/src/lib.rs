/**
 * AVIF still-image support for Mars. This crate reads the HEIF container, parses AV1 OBU and frame headers, and reports picture size; AV1 tile decoding is the next stage.
 * It is std only, and untrusted input is bounded so that bad bytes return an Error and never panic or allocate without limit.
 */
mod api;
mod av1;
mod bits;
mod boxes;
mod constants;
mod container;
mod error;
mod frame;
mod iloc;
mod items;
mod meta;
mod obu;
mod params;
mod properties;
mod reader;
mod sequence;
mod stream;

pub use api::{Image, decode, dimensions};
pub use error::{Error, Result};
