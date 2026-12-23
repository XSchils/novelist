//! The pages Ctrl+1 to 4 pick from, each with colours that stay readable on it.

/// Colours as 0xRRGGBB.
pub struct Paper {
    pub page: u32,
    pub ink: u32,
    /// What a shortcut does, in the guide.
    pub soft: u32,
    /// The chapter's length, until the mouse is over it.
    pub faint: u32,
    /// Selected text's background.
    pub mark: u32,
}

const fn paper([page, ink, soft, faint, mark]: [u32; 5]) -> Paper {
    Paper { page, ink, soft, faint, mark }
}

/// In the order of their keys; the first is the default.
pub const PAPERS: [Paper; 4] = [
    // Cream
    paper([0xF4ECD8, 0x2B2620, 0x6A6050, 0xBFB294, 0xC3D0DC]),
    // Manuscript
    paper([0xE6D9BE, 0x2A2219, 0x5E5341, 0xAFA083, 0xB4BFC4]),
    // Newsprint
    paper([0xDEDBD3, 0x252523, 0x5A5850, 0xA9A69C, 0xB3BFCF]),
    // White
    paper([0xFAF7F2, 0x212121, 0x6B665E, 0xC7BFB5, 0xC7D9F5]),
];

/// Reads the saved index into [`PAPERS`]; the default for anything else.
pub fn parse(text: &str) -> usize {
    text.trim().parse().ok().filter(|&i| i < PAPERS.len()).unwrap_or(0)
}
