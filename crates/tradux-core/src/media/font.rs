//! Universal font representation.

/// Hint describing the original container format of a [`Font`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FontFormat {
    /// TrueType outlines (`ttf`).
    TrueType,
    /// OpenType CFF/CFF2 outlines (`otf`).
    OpenType,
    /// WOFF 1.0 web font container.
    Woff,
    /// WOFF 2.0 web font container.
    Woff2,
}

/// Universal font representation carrying raw SFNT bytes plus optional parsed metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Font {
    /// Raw SFNT table payload (unpacked TTF/OTF bytes).
    pub raw_sfnt: Vec<u8>,
    /// Optional parsed font family name (for example `"Inter"`).
    pub family: Option<String>,
    /// Optional parsed subfamily / style name (for example `"Regular"`).
    pub subfamily: Option<String>,
    /// Optional units per em from the `head` table.
    pub units_per_em: Option<u16>,
    /// Optional glyph count from the `maxp` table.
    pub glyph_count: Option<u16>,
    /// Optional original container format hint.
    pub format_hint: Option<FontFormat>,
}

impl Font {
    /// Construct a [`Font`] from raw SFNT bytes with no parsed metadata.
    #[must_use]
    pub const fn new(raw_sfnt: Vec<u8>) -> Self {
        Self {
            raw_sfnt,
            family: None,
            subfamily: None,
            units_per_em: None,
            glyph_count: None,
            format_hint: None,
        }
    }
}
