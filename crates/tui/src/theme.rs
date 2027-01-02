use ratatui::style::Color;

/// Semantic color palette used across the TUI.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Global personal library accent.
    pub global: Color,
    /// Project `.bib` library accent.
    pub project: Color,
    /// Historical sync base accent (three-way conflicts).
    pub base: Color,
    /// Metadata field names (e.g. `title`, `authors`).
    pub field: Color,
    /// Conflicts and errors.
    pub conflict: Color,
    /// Clean merges, healthy status, and confirmations.
    pub merge: Color,
    /// Secondary/dimmed metadata and ignored items.
    pub muted: Color,
    /// Focused tabs, borders, and active highlights.
    pub accent: Color,
    /// Selected list row background.
    pub selection_bg: Color,
}

impl Theme {
    /// Tokyo Night palette.
    pub const fn tokyo_night() -> Self {
        Self {
            global: Color::Rgb(0x7d, 0xcf, 0xff),       // #7dcfff
            project: Color::Rgb(0xe0, 0xaf, 0x68),      // #e0af68
            base: Color::Rgb(0x7a, 0xa2, 0xf7),         // #7aa2f7
            field: Color::Rgb(0xbb, 0x9a, 0xf7),        // #bb9af7
            conflict: Color::Rgb(0xf7, 0x76, 0x8e),     // #f7768e
            merge: Color::Rgb(0x9e, 0xce, 0x6a),        // #9ece6a
            muted: Color::Rgb(0x56, 0x5f, 0x89),        // #565f89
            accent: Color::Rgb(0x7d, 0xcf, 0xff),       // #7dcfff
            selection_bg: Color::Rgb(0x29, 0x2e, 0x42), // #292e42
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::tokyo_night()
    }
}
