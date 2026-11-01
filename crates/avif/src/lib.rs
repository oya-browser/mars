/**
 * AVIF still-image support for Mars. This crate reads the HEIF container, parses AV1 OBU and frame headers, and reports picture size; AV1 tile decoding is the next stage.
 * It is std only, and untrusted input is bounded so that bad bytes return an Error and never panic or allocate without limit.
 */
mod api;
mod av1;
mod bits;
mod boxes;
// The generated default CDFs are consumed by the block syntax as it lands.
#[allow(dead_code)]
mod cdf_tables;
mod constants;
mod container;
// The per-tile contexts are used by the block syntax, which is not built yet.
#[allow(dead_code)]
mod context;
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
// The symbol decoder's entry points are called by the block syntax, which is not built yet.
#[allow(dead_code)]
mod symbol;

pub use api::{Image, decode, dimensions};
pub use error::{Error, Result};
