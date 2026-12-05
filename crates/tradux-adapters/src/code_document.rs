//! Cross-medium [`CodeToDocumentAdapter`] wrapping [`Media::Code`] inside a
//! fenced [`Block::CodeBlock`] in a [`Media::Document`].

use std::fmt::Write as _;

use tradux_core::Adapter;
use tradux_core::Block;
use tradux_core::Cost;
use tradux_core::Document;
use tradux_core::Error;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;

const ADAPTER_ID: &str = "code-to-document";

/// Cross-medium adapter wrapping [`Media::Code`] in a semantic
/// [`Media::Document`] containing a fenced [`Block::CodeBlock`].
///
/// If textual `source` is present, it is emitted verbatim with `code.language`
/// as the fence tag. If only `binary` bytes are present, a canonical 16-byte
/// hexadecimal + ASCII dump is generated with language `"hexdump"`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CodeToDocumentAdapter;

impl CodeToDocumentAdapter {
    /// Construct a new [`CodeToDocumentAdapter`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Adapter for CodeToDocumentAdapter {
    fn id(&self) -> &'static str {
        ADAPTER_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Code
    }

    fn target_medium(&self) -> Medium {
        Medium::Document
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let mut reasons = vec!["cross-medium code-to-document adaptation"];
        if let Media::Code { code, .. } = media {
            if code.source.is_empty() && code.binary.is_some() {
                reasons.push("binary code formatted as hexadecimal dump");
            } else if code.binary.is_some() {
                reasons.push("compiled binary payload omitted; source code wrapped in code block");
            }
        }
        Lossiness::lossy(self.cost(), reasons)
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let Media::Code { code, metadata } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Code,
                actual: media.medium(),
            });
        };

        let block = if !code.source.is_empty() {
            let language = (!code.language.is_empty()).then_some(code.language);
            Block::CodeBlock {
                language,
                code: code.source,
            }
        } else if let Some(binary) = code.binary {
            Block::CodeBlock {
                language: Some("hexdump".to_owned()),
                code: format_hexdump(&binary),
            }
        } else {
            let language = (!code.language.is_empty()).then_some(code.language);
            Block::CodeBlock {
                language,
                code: String::new(),
            }
        };

        let mut out = Media::document(Document::new(vec![block]));
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}

fn format_hexdump(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (line_idx, chunk) in bytes.chunks(16).enumerate() {
        if line_idx > 0 {
            out.push('\n');
        }
        let offset = line_idx * 16;
        let _ = write!(out, "{offset:08x}  ");
        for i in 0..16 {
            if i == 8 {
                out.push(' ');
            }
            if let Some(&b) = chunk.get(i) {
                let _ = write!(out, "{b:02x} ");
            } else {
                out.push_str("   ");
            }
        }
        out.push_str(" |");
        for &b in chunk {
            let ch = if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            };
            out.push(ch);
        }
        out.push('|');
    }
    out
}
