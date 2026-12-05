//! Universal semantic document AST, spreadsheet workbook, and fixed-layout document representations.

use crate::media::image::Image;
use crate::metadata::AnonymizePolicy;
use crate::metadata::MetadataCategory;

/// Column alignment in a [`Block::Table`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Alignment {
    /// No explicit alignment.
    #[default]
    None,
    /// Left-aligned column.
    Left,
    /// Center-aligned column.
    Center,
    /// Right-aligned column.
    Right,
}

/// Inline element within a [`Document`] block.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Inline {
    /// Plain text run.
    Text(String),
    /// Emphasised (italic) content.
    Emphasis(Vec<Self>),
    /// Strongly emphasised (bold) content.
    Strong(Vec<Self>),
    /// Struck-through content.
    Strikethrough(Vec<Self>),
    /// Inline code span.
    Code(String),
    /// Hyperlink.
    Link {
        /// Destination URL or reference.
        url: String,
        /// Optional link title / tooltip.
        title: Option<String>,
        /// Visible link content.
        content: Vec<Self>,
    },
    /// Inline image reference.
    Image {
        /// Image source URL or path.
        src: String,
        /// Alternative text description.
        alt: String,
        /// Optional image title.
        title: Option<String>,
    },
    /// Soft line break (typically rendered as a space).
    SoftBreak,
    /// Hard line break.
    HardBreak,
}

/// Block-level element within a [`Document`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Block {
    /// Section heading (`level` typically `1..=6`).
    Heading {
        /// Heading level (`1..=6`).
        level: u8,
        /// Inline heading text.
        content: Vec<Inline>,
    },
    /// Paragraph of inline elements.
    Paragraph(Vec<Inline>),
    /// Fenced or indented code block.
    CodeBlock {
        /// Optional language tag (e.g. `"rust"`).
        language: Option<String>,
        /// Literal code text.
        code: String,
    },
    /// Block quotation containing nested blocks.
    BlockQuote(Vec<Self>),
    /// Ordered or unordered list.
    List {
        /// `true` for an ordered list, `false` for bulleted.
        ordered: bool,
        /// Starting index for ordered lists (typically `Some(1)`).
        start: Option<u64>,
        /// List items, each containing one or more blocks.
        items: Vec<Vec<Self>>,
    },
    /// Structured table.
    Table {
        /// Header row cells.
        headers: Vec<Vec<Inline>>,
        /// Per-column alignment hints.
        alignments: Vec<Alignment>,
        /// Body rows (`rows[row][col]` of inline content).
        rows: Vec<Vec<Vec<Inline>>>,
    },
    /// Horizontal rule / thematic break.
    ThematicBreak,
    /// Standalone block-level image.
    Image {
        /// Image source URL or path.
        src: String,
        /// Alternative text description.
        alt: String,
        /// Optional image title.
        title: Option<String>,
    },
    /// Format-specific raw block content (for example raw HTML).
    Raw {
        /// Format identifier (e.g. `"html"`, `"latex"`).
        format: String,
        /// Raw block source.
        content: String,
    },
}

/// Universal semantic document AST (Markdown, HTML, DOCX, Typst, ...).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Document {
    /// Optional document title.
    pub title: Option<String>,
    /// Top-level block elements in reading order.
    pub blocks: Vec<Block>,
}

impl Document {
    /// Construct a [`Document`] from top-level blocks.
    #[must_use]
    pub const fn new(blocks: Vec<Block>) -> Self {
        Self {
            title: None,
            blocks,
        }
    }
}

/// Value stored in a single [`Sheet`] cell.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub enum CellValue {
    /// Empty cell.
    #[default]
    Empty,
    /// Boolean value.
    Bool(bool),
    /// Signed 64-bit integer value.
    Int(i64),
    /// 64-bit IEEE 754 floating-point value.
    Float(f64),
    /// UTF-8 string value.
    String(String),
    /// Formula expression with an optional cached evaluation result.
    Formula {
        /// Formula expression string (e.g. `"=SUM(A1:A10)"`).
        expression: String,
        /// Optional cached evaluated cell value.
        cached: Option<Box<Self>>,
    },
}

/// A single worksheet inside a [`Spreadsheet`].
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Sheet {
    /// Worksheet name.
    pub name: String,
    /// Row-major grid of cell values (`rows[row][col]`).
    pub rows: Vec<Vec<CellValue>>,
}

impl Sheet {
    /// Construct a [`Sheet`] with the given name and rows.
    #[must_use]
    pub fn new(name: impl Into<String>, rows: Vec<Vec<CellValue>>) -> Self {
        Self {
            name: name.into(),
            rows,
        }
    }
}

/// Universal tabular spreadsheet workbook (XLSX, ODS, CSV, ...).
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Spreadsheet {
    /// Ordered worksheets in the workbook.
    pub sheets: Vec<Sheet>,
}

impl Spreadsheet {
    /// Construct a [`Spreadsheet`] from a list of worksheets.
    #[must_use]
    pub const fn new(sheets: Vec<Sheet>) -> Self {
        Self { sheets }
    }
}

/// Positioned text run on a [`FixedPage`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct FixedTextRun {
    /// UTF-8 text content.
    pub text: String,
    /// Horizontal origin in PostScript points (`1/72` inch).
    pub x_pt: f32,
    /// Vertical origin in PostScript points (`1/72` inch).
    pub y_pt: f32,
    /// Font size in points.
    pub font_size_pt: f32,
    /// Optional font family name.
    pub font_name: Option<String>,
}

impl FixedTextRun {
    /// Construct a positioned [`FixedTextRun`] with no explicit font name.
    #[must_use]
    pub fn new(text: impl Into<String>, x_pt: f32, y_pt: f32, font_size_pt: f32) -> Self {
        Self {
            text: text.into(),
            x_pt,
            y_pt,
            font_size_pt,
            font_name: None,
        }
    }
}

/// Positioned raster image on a [`FixedPage`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct FixedImage {
    /// Horizontal origin in PostScript points.
    pub x_pt: f32,
    /// Vertical origin in PostScript points.
    pub y_pt: f32,
    /// Rendered width in PostScript points.
    pub width_pt: f32,
    /// Rendered height in PostScript points.
    pub height_pt: f32,
    /// Embedded raster image.
    pub image: Image,
}

impl FixedImage {
    /// Construct a positioned [`FixedImage`].
    #[must_use]
    pub const fn new(x_pt: f32, y_pt: f32, width_pt: f32, height_pt: f32, image: Image) -> Self {
        Self {
            x_pt,
            y_pt,
            width_pt,
            height_pt,
            image,
        }
    }
}

/// A single fixed-layout page (e.g. a PDF page).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct FixedPage {
    /// Page width in PostScript points (A4 = `595.28`, US Letter = `612.0`).
    pub width_pt: f32,
    /// Page height in PostScript points (A4 = `841.89`, US Letter = `792.0`).
    pub height_pt: f32,
    /// Extracted plain text for the page.
    pub text: String,
    /// Positioned text runs on the page.
    pub runs: Vec<FixedTextRun>,
    /// Positioned images embedded on the page.
    pub images: Vec<FixedImage>,
}

impl FixedPage {
    /// Construct an empty [`FixedPage`] with the given dimensions in points.
    #[must_use]
    pub const fn new(width_pt: f32, height_pt: f32) -> Self {
        Self {
            width_pt,
            height_pt,
            text: String::new(),
            runs: Vec::new(),
            images: Vec::new(),
        }
    }
}

/// Universal fixed-layout document representation (PDF write and text extraction).
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct FixedDocument {
    /// Ordered fixed-layout pages.
    pub pages: Vec<FixedPage>,
    /// Optional raw PDF bytes for lossless pass-through when supported.
    pub raw_pdf: Option<Vec<u8>>,
}

impl FixedDocument {
    /// Construct a [`FixedDocument`] from a list of pages.
    #[must_use]
    pub const fn new(pages: Vec<FixedPage>) -> Self {
        Self {
            pages,
            raw_pdf: None,
        }
    }

    /// Strip embedded metadata from raw pass-through bytes and embedded page
    /// images according to `policy`, returning the number of stripped items.
    ///
    /// Logical field keys evaluated against `policy`:
    /// - `"fixed.raw_pdf"` ([`MetadataCategory::Opaque`])
    pub fn anonymize(&mut self, policy: &AnonymizePolicy) -> usize {
        if policy.is_noop() {
            return 0;
        }
        let mut stripped = 0_usize;
        if self.raw_pdf.is_some()
            && policy.should_strip_field("fixed.raw_pdf", MetadataCategory::Opaque)
        {
            self.raw_pdf = None;
            stripped += 1;
        }
        for page in &mut self.pages {
            for fixed_img in &mut page.images {
                stripped += fixed_img.image.anonymize(policy);
            }
        }
        stripped
    }
}
