/** Frame-wide state that the tiles of one frame fill in and the later stages read: the per-4x4 grid, CDEF indices, loop-restoration units, the palette list, and the transform blocks with their dequantised coefficients. */
use super::constants::{FRAME_LF_COUNT, PALETTE_COLORS};
use super::grid::{CdefGrid, MiGrid};
use super::lr::LrUnit;
use crate::frame::FrameHeader;
use crate::sequence::Sequence;

/** A palette used by one or more blocks: the colours of Y, U and V, the sizes, and the colour-index maps that predict the block's samples. */
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PaletteInfo {
    pub(crate) colors: [[u16; PALETTE_COLORS]; 3],
    pub(crate) size: [usize; 2],
    pub(crate) map_y: Vec<u8>,
    pub(crate) map_uv: Vec<u8>,
}

/** One transform block's parse output: where it sits in its plane, its transform size and type, and the dequantised coefficients that are not zero, as (raster position, value) pairs. */
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TxBlock {
    pub(crate) plane: u8,
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) tx_size: u8,
    pub(crate) tx_type: u8,
    pub(crate) coeffs: Vec<(u16, i32)>,
}

/** The loop-restoration units of one plane, row-major. Units are empty when the plane's restoration type is none. */
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LrPlane {
    pub(crate) unit_rows: usize,
    pub(crate) unit_cols: usize,
    pub(crate) units: Vec<LrUnit>,
}

/** Everything a frame's tiles produce. */
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FrameState {
    pub(crate) mi: MiGrid,
    pub(crate) cdef: CdefGrid,
    pub(crate) lr: [LrPlane; 3],
    pub(crate) palettes: Vec<PaletteInfo>,
    pub(crate) tx_blocks: Vec<TxBlock>,
}

impl FrameState {
    /** Empty state sized for the frame: the grids cover its mode-info units, and each restored plane gets its unit array. */
    pub(crate) fn new(seq: &Sequence, hdr: &FrameHeader) -> Self {
        let rows = hdr.size.mi_rows as usize;
        let cols = hdr.size.mi_cols as usize;
        let mut lr: [LrPlane; 3] = Default::default();
        for (plane, slot) in lr.iter_mut().enumerate().take(seq.color.num_planes()) {
            *slot = super::lr::plane_units(hdr, seq, plane);
        }
        let _ = FRAME_LF_COUNT;
        Self {
            mi: MiGrid::new(rows, cols),
            cdef: CdefGrid::new(rows, cols),
            lr,
            palettes: Vec::new(),
            tx_blocks: Vec::new(),
        }
    }
}
