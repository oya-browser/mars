/**
 * AVIF still-image support for Mars. This crate reads the HEIF container and reports picture size; AV1 sample decoding is the next stage.
 * It is std only, and untrusted input is bounded so that bad bytes return an Error and never panic or allocate without limit.
 */
mod api;
mod boxes;
mod constants;
mod container;
mod error;
mod iloc;
mod items;
mod meta;
mod properties;
mod reader;

pub use api::{Image, decode, dimensions};
pub use error::{Error, Result};
