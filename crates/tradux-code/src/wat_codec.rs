//! WebAssembly Text Format (WAT) decoder and encoder.
//!
//! Clean-room implementation from the
//! [WebAssembly Core Specification — Text Format](https://webassembly.github.io/spec/core/text/index.html).

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Format metadata for WebAssembly Text Format (`.wat`).
pub static WAT_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("wat"),
    name: "WebAssembly Text",
    medium: Medium::Code,
    extensions: &["wat"],
    mime_types: &["text/wat", "text/plain"],
    lossless: true,
};

/// Decodes WebAssembly Text Format (`.wat`) into [`tradux_core::Media::Code`],
/// compiling the textual module to validated WebAssembly binary bytes.
#[cfg(feature = "wat-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WatDecoder;

#[cfg(feature = "wat-decode")]
impl tradux_core::Decoder for WatDecoder {
    fn format(&self) -> &FormatInfo {
        &WAT_FORMAT
    }

    fn decode(
        &self,
        src: &mut dyn tradux_core::ReadSeek,
    ) -> tradux_core::Result<tradux_core::Media> {
        let mut raw = Vec::new();
        src.read_to_end(&mut raw)?;
        let source = String::from_utf8(raw).map_err(|err| {
            tradux_core::Error::decode(WAT_FORMAT.id.clone(), format!("invalid UTF-8: {err}"))
        })?;
        let binary = wat::parse_str(&source).map_err(|err| {
            tradux_core::Error::decode(WAT_FORMAT.id.clone(), format!("invalid WAT: {err}"))
        })?;
        let mut code = tradux_core::Code::from_source("wat", source);
        code.binary = Some(binary);
        Ok(tradux_core::Media::code(code))
    }
}

/// Encodes [`tradux_core::Media::Code`] into WebAssembly Text Format (`.wat`).
///
/// If the input already carries `"wat"` source text, it is written verbatim.
/// Otherwise, any WebAssembly binary payload is disassembled into canonical WAT
/// via `wasmprinter`.
#[cfg(feature = "wat-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WatEncoder;

#[cfg(feature = "wat-encode")]
impl tradux_core::Encoder for WatEncoder {
    fn format(&self) -> &FormatInfo {
        &WAT_FORMAT
    }

    fn lossiness(&self, media: &tradux_core::Media) -> tradux_core::Lossiness {
        if let tradux_core::Media::Code { code, .. } = media
            && code.language != "wat"
            && code.language != "wasm"
        {
            return tradux_core::Lossiness::lossy(
                tradux_core::Cost::LOSSY,
                vec!["non-WebAssembly code cannot be represented losslessly as WAT"],
            );
        }
        tradux_core::Lossiness::lossless()
    }

    fn encode(
        &self,
        media: &tradux_core::Media,
        dst: &mut dyn std::io::Write,
    ) -> tradux_core::Result<()> {
        let tradux_core::Media::Code { code, .. } = media else {
            return Err(tradux_core::Error::IncompatibleMedium {
                expected: Medium::Code,
                actual: media.medium(),
            });
        };

        if code.language == "wat" && !code.source.is_empty() {
            dst.write_all(code.source.as_bytes())?;
            return Ok(());
        }

        if let Some(binary) = &code.binary {
            let wat_text = wasmprinter::print_bytes(binary).map_err(|err| {
                tradux_core::Error::encode(
                    WAT_FORMAT.id.clone(),
                    format!("failed to disassemble WASM to WAT: {err}"),
                )
            })?;
            dst.write_all(wat_text.as_bytes())?;
            return Ok(());
        }

        Err(tradux_core::Error::encode(
            WAT_FORMAT.id.clone(),
            format!(
                "cannot encode `{}` code without WAT source or WASM binary payload",
                code.language
            ),
        ))
    }
}
