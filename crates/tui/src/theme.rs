use ratatui::style::Color;

/// Available built-in color palettes for the TUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeId {
    #[default]
    TokyoNight,
    Nord,
}

impl ThemeId {
    pub const fn label(self) -> &'static str {
        match self {
            Self::TokyoNight => "Tokyo Night",
            Self::Nord => "Nord",
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::TokyoNight => Self::Nord,
            Self::Nord => Self::TokyoNight,
        }
    }
}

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
    pub const fn from_id(id: ThemeId) -> Self {
        match id {
            ThemeId::TokyoNight => Self::tokyo_night(),
            ThemeId::Nord => Self::nord(),
        }
    }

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

    /// Nord palette.
    pub const fn nord() -> Self {
        Self {
            global: Color::Rgb(0x88, 0xc0, 0xd0),       // #88c0d0
            project: Color::Rgb(0xeb, 0xcb, 0x8b),      // #ebcb8b
            base: Color::Rgb(0x81, 0xa1, 0xc1),         // #81a1c1
            field: Color::Rgb(0xb4, 0x8e, 0xad),        // #b48ead
            conflict: Color::Rgb(0xbf, 0x61, 0x6a),     // #bf616a
            merge: Color::Rgb(0xa3, 0xbe, 0x8c),        // #a3be8c
            muted: Color::Rgb(0x4c, 0x56, 0x6a),        // #4c566a
            accent: Color::Rgb(0x88, 0xc0, 0xd0),       // #88c0d0
            selection_bg: Color::Rgb(0x3b, 0x42, 0x52), // #3b4252
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::tokyo_night()
    }
}
