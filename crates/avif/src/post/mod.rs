/** Post-filters that run on a frame's reconstructed samples after every tile is decoded (spec 7.14 to 7.17, in the order decode_frame_wrapup gives): the deblocking loop filter, then CDEF, then loop restoration. Each stage reads the previous stage's output; the restoration stage needs both the deblocked and the CDEF planes. */
mod cdef;
mod deblock;

use crate::frame::FrameHeader;
use crate::recon::Plane;
use crate::sequence::Sequence;
use crate::tile::FrameState;

pub(crate) use cdef::cdef_frame;
pub(crate) use deblock::filter_frame as deblock_frame;

/** Run the post-filters that exist so far on a decoded frame: deblocking, then CDEF. The result is the CDEF output; loop restoration adds its own stage later. */
pub(crate) fn filter(seq: &Sequence, hdr: &FrameHeader, fs: &mut FrameState) -> [Plane; 3] {
    deblock_frame(seq, hdr, fs);
    cdef_frame(seq, hdr, fs)
}
