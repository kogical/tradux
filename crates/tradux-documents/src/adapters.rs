//! Cross-medium adapters between [`Medium::Document`] and [`Medium::FixedLayout`].
//!
//! - [`DocumentToFixedDocument`] lays out semantic [`Document`] blocks onto
//!   paginated A4 [`FixedPage`]s so Markdown/HTML/DOCX/Typst/EPUB/TXT can be
//!   converted to PDF.
//! - [`FixedDocumentToDocument`] performs high-cost lossy text extraction from
//!   [`FixedDocument`] pages into [`Document`] paragraphs so PDF can be
//!   converted to Markdown/HTML/TXT.

use tradux_core::Adapter;
use tradux_core::Block;
use tradux_core::Cost;
use tradux_core::Document;
use tradux_core::Error;
use tradux_core::FixedDocument;
use tradux_core::FixedPage;
use tradux_core::FixedTextRun;
use tradux_core::Inline;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;

use crate::common::block_to_plain_paragraphs;
use crate::common::inlines_to_plain_text;

const PAGE_WIDTH_PT: f32 = 595.28;
const PAGE_HEIGHT_PT: f32 = 841.89;
const MARGIN_X_PT: f32 = 54.0;
const MARGIN_TOP_PT: f32 = 54.0;
const MARGIN_BOTTOM_PT: f32 = 54.0;

/// Adapter laying out a semantic [`Document`] into paginated A4
/// [`FixedDocument`] pages.
#[derive(Debug, Default, Clone, Copy)]
pub struct DocumentToFixedDocument;

impl Adapter for DocumentToFixedDocument {
    fn id(&self) -> &'static str {
        "document-to-fixed-document"
    }

    fn source_medium(&self) -> Medium {
        Medium::Document
    }

    fn target_medium(&self) -> Medium {
        Medium::FixedLayout
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(
            self.cost(),
            vec!["paginating semantic document into fixed-layout pages discards AST structure"],
        )
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let (document, metadata) = match media {
            Media::Document { document, metadata } => (document, metadata),
            other => {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::Document,
                    actual: other.medium(),
                });
            }
        };

        let mut layout = PageLayout::new();

        if let Some(title) = &document.title
            && !title.is_empty()
        {
            layout.write_wrapped(title, 20.0, None, 0.0);
            layout.advance(10.0);
        }

        for block in &document.blocks {
            layout.render_block(block, 0.0);
        }

        let pages = layout.finish();
        Ok(Media::FixedDocument {
            document: FixedDocument::new(pages),
            metadata,
        })
    }
}

struct PageLayout {
    pages: Vec<FixedPage>,
    current: FixedPage,
    cursor_y: f32,
}

impl PageLayout {
    fn new() -> Self {
        Self {
            pages: Vec::new(),
            current: FixedPage::new(PAGE_WIDTH_PT, PAGE_HEIGHT_PT),
            cursor_y: PAGE_HEIGHT_PT - MARGIN_TOP_PT,
        }
    }

    fn new_page(&mut self) {
        let finished = std::mem::replace(
            &mut self.current,
            FixedPage::new(PAGE_WIDTH_PT, PAGE_HEIGHT_PT),
        );
        self.pages.push(finished);
        self.cursor_y = PAGE_HEIGHT_PT - MARGIN_TOP_PT;
    }

    fn advance(&mut self, pts: f32) {
        self.cursor_y -= pts;
        if self.cursor_y < MARGIN_BOTTOM_PT {
            self.new_page();
        }
    }

    fn write_line(&mut self, text: &str, font_size: f32, font_name: Option<&str>, indent: f32) {
        let line_height = font_size * 1.4;
        if self.cursor_y - font_size < MARGIN_BOTTOM_PT {
            self.new_page();
        }
        let y = self.cursor_y - font_size;
        let mut run = FixedTextRun::new(text, MARGIN_X_PT + indent, y, font_size);
        run.font_name = font_name.map(ToOwned::to_owned);
        self.current.runs.push(run);
        if !self.current.text.is_empty() {
            self.current.text.push('\n');
        }
        self.current.text.push_str(text);
        self.cursor_y -= line_height;
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positive line width divided by approximate glyph width is small"
    )]
    fn write_wrapped(&mut self, text: &str, font_size: f32, font_name: Option<&str>, indent: f32) {
        let usable_width = (PAGE_WIDTH_PT - 2.0 * MARGIN_X_PT - indent).max(72.0);
        let approx_char_width = font_size * 0.55;
        let max_chars = ((usable_width / approx_char_width) as usize).max(12);

        for raw_line in text.split('\n') {
            if raw_line.trim().is_empty() {
                self.advance(font_size * 0.6);
                continue;
            }
            let mut current_line = String::new();
            for word in raw_line.split_whitespace() {
                if current_line.is_empty() {
                    current_line.push_str(word);
                } else if current_line.chars().count() + 1 + word.chars().count() <= max_chars {
                    current_line.push(' ');
                    current_line.push_str(word);
                } else {
                    self.write_line(&current_line, font_size, font_name, indent);
                    current_line.clear();
                    current_line.push_str(word);
                }
            }
            if !current_line.is_empty() {
                self.write_line(&current_line, font_size, font_name, indent);
            }
        }
    }

    fn render_block(&mut self, block: &Block, indent: f32) {
        match block {
            Block::Heading { level, content } => {
                let size = match level {
                    1 => 18.0,
                    2 => 15.0,
                    3 => 13.0,
                    _ => 11.5,
                };
                let text = inlines_to_plain_text(content);
                if !text.is_empty() {
                    self.write_wrapped(&text, size, Some("Helvetica"), indent);
                    self.advance(6.0);
                }
            }
            Block::Paragraph(inlines) => {
                let text = inlines_to_plain_text(inlines);
                if !text.is_empty() {
                    self.write_wrapped(&text, 11.0, Some("Helvetica"), indent);
                    self.advance(6.0);
                }
            }
            Block::CodeBlock { code, .. } => {
                for line in code.trim_end_matches('\n').split('\n') {
                    self.write_line(line, 9.5, Some("Courier"), indent + 12.0);
                }
                self.advance(6.0);
            }
            Block::BlockQuote(children) => {
                for child in children {
                    self.render_block(child, indent + 18.0);
                }
            }
            Block::List {
                ordered,
                start,
                items,
            } => {
                let base = start.unwrap_or(1);
                for (idx, item_blocks) in items.iter().enumerate() {
                    let mut parts = Vec::new();
                    for child in item_blocks {
                        block_to_plain_paragraphs(child, &mut parts);
                    }
                    let prefix = if *ordered {
                        format!("{}. ", base.saturating_add(idx as u64))
                    } else {
                        "- ".to_owned()
                    };
                    let joined = format!("{prefix}{}", parts.join(" "));
                    self.write_wrapped(&joined, 11.0, Some("Helvetica"), indent + 12.0);
                }
                self.advance(6.0);
            }
            Block::Table { headers, rows, .. } => {
                if !headers.is_empty() {
                    let line = headers
                        .iter()
                        .map(|c| inlines_to_plain_text(c))
                        .collect::<Vec<_>>()
                        .join(" | ");
                    self.write_wrapped(&line, 10.5, Some("Helvetica"), indent);
                }
                for row in rows {
                    let line = row
                        .iter()
                        .map(|c| inlines_to_plain_text(c))
                        .collect::<Vec<_>>()
                        .join(" | ");
                    self.write_wrapped(&line, 10.5, Some("Helvetica"), indent);
                }
                self.advance(6.0);
            }
            Block::ThematicBreak => {
                self.write_line(
                    "----------------------------------------",
                    10.0,
                    Some("Courier"),
                    indent,
                );
                self.advance(6.0);
            }
            Block::Image { alt, src, .. } => {
                let label = if alt.is_empty() { src } else { alt };
                if !label.is_empty() {
                    self.write_wrapped(label, 10.0, Some("Helvetica"), indent);
                    self.advance(6.0);
                }
            }
            Block::Raw { content, .. } if !content.trim().is_empty() => {
                self.write_wrapped(content.trim(), 10.0, Some("Courier"), indent);
                self.advance(6.0);
            }
            _ => {}
        }
    }

    fn finish(mut self) -> Vec<FixedPage> {
        if !self.current.runs.is_empty() || !self.current.text.is_empty() || self.pages.is_empty() {
            self.pages.push(self.current);
        }
        self.pages
    }
}

/// High-cost lossy adapter extracting plain text from a [`FixedDocument`] into
/// a semantic [`Document`].
#[derive(Debug, Default, Clone, Copy)]
pub struct FixedDocumentToDocument;

impl Adapter for FixedDocumentToDocument {
    fn id(&self) -> &'static str {
        "fixed-document-to-document"
    }

    fn source_medium(&self) -> Medium {
        Medium::FixedLayout
    }

    fn target_medium(&self) -> Medium {
        Medium::Document
    }

    fn cost(&self) -> Cost {
        Cost::new(Cost::CROSS_MEDIUM.value().saturating_mul(2))
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(
            self.cost(),
            vec![
                "extracting text from fixed-layout pages discards visual layout, typography, and embedded graphics",
            ],
        )
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let (fixed, metadata) = match media {
            Media::FixedDocument { document, metadata } => (document, metadata),
            other => {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::FixedLayout,
                    actual: other.medium(),
                });
            }
        };

        let mut blocks = Vec::new();
        for page in &fixed.pages {
            if !page.text.trim().is_empty() {
                for chunk in page.text.split("\n\n") {
                    let lines: Vec<&str> = chunk
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .collect();
                    if lines.is_empty() {
                        continue;
                    }
                    let mut inlines = Vec::new();
                    for (idx, line) in lines.iter().enumerate() {
                        if idx > 0 {
                            inlines.push(Inline::HardBreak);
                        }
                        inlines.push(Inline::Text((*line).to_owned()));
                    }
                    blocks.push(Block::Paragraph(inlines));
                }
            } else if !page.runs.is_empty() {
                for run in &page.runs {
                    let trimmed = run.text.trim();
                    if !trimmed.is_empty() {
                        blocks.push(Block::Paragraph(vec![Inline::Text(trimmed.to_owned())]));
                    }
                }
            }
        }

        Ok(Media::Document {
            document: Document::new(blocks),
            metadata,
        })
    }
}
