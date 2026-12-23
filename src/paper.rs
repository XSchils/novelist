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

/// In the order of their keys; the first is the default.
pub const PAPERS: [Paper; 4] = [
    // Cream
    Paper { page: 0xF4ECD8, ink: 0x2B2620, soft: 0x6A6050, faint: 0xBFB294, mark: 0xC3D0DC },
    // Manuscript
    Paper { page: 0xE6D9BE, ink: 0x2A2219, soft: 0x5E5341, faint: 0xAFA083, mark: 0xB4BFC4 },
    // Newsprint
    Paper { page: 0xDEDBD3, ink: 0x252523, soft: 0x5A5850, faint: 0xA9A69C, mark: 0xB3BFCF },
    // White
    Paper { page: 0xFAF7F2, ink: 0x212121, soft: 0x6B665E, faint: 0xC7BFB5, mark: 0xC7D9F5 },
];

/// Reads the saved index into [`PAPERS`]; the default for anything else.
pub fn parse(text: &str) -> usize {
    text.trim().parse().ok().filter(|&i| i < PAPERS.len()).unwrap_or(0)
}
