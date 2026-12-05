//! WebAssembly Binary Format (WASM) decoder and encoder.
//!
//! Clean-room implementation from the
//! [WebAssembly Core Specification — Binary Format](https://webassembly.github.io/spec/core/binary/index.html).

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Format metadata for WebAssembly Binary Format (`.wasm`).
pub static WASM_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("wasm"),
    name: "WebAssembly Binary",
    medium: Medium::Code,
    extensions: &["wasm"],
    mime_types: &["application/wasm"],
    lossless: true,
};

/// WebAssembly binary magic header (`\0asm`).
#[cfg(feature = "wasm-decode")]
const WASM_MAGIC: [u8; 4] = *b"\0asm";

/// Decodes WebAssembly Binary Format (`.wasm`) into [`tradux_core::Media::Code`],
/// validating the module and disassembling a textual WAT view.
#[cfg(feature = "wasm-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WasmDecoder;

#[cfg(feature = "wasm-decode")]
impl tradux_core::Decoder for WasmDecoder {
    fn format(&self) -> &FormatInfo {
        &WASM_FORMAT
    }

    fn decode(
        &self,
        src: &mut dyn tradux_core::ReadSeek,
    ) -> tradux_core::Result<tradux_core::Media> {
        let mut binary = Vec::new();
        src.read_to_end(&mut binary)?;
        if binary.len() < 8 || binary[..4] != WASM_MAGIC {
            return Err(tradux_core::Error::decode(
                WASM_FORMAT.id.clone(),
                "missing WebAssembly binary magic header (`\\0asm`)",
            ));
        }
        let disassembled = wasmprinter::print_bytes(&binary).map_err(|err| {
            tradux_core::Error::decode(
                WASM_FORMAT.id.clone(),
                format!("invalid WebAssembly binary: {err}"),
            )
        })?;
        let mut code = tradux_core::Code::from_binary("wasm", binary);
        code.source = disassembled;
        Ok(tradux_core::Media::code(code))
    }
}

/// Encodes [`tradux_core::Media::Code`] into WebAssembly Binary Format (`.wasm`).
///
/// Writes the compiled WebAssembly binary payload directly when present, or
/// parses WAT source text into a WebAssembly binary module.
#[cfg(feature = "wasm-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WasmEncoder;

#[cfg(feature = "wasm-encode")]
impl tradux_core::Encoder for WasmEncoder {
    fn format(&self) -> &FormatInfo {
        &WASM_FORMAT
    }

    fn lossiness(&self, media: &tradux_core::Media) -> tradux_core::Lossiness {
        if let tradux_core::Media::Code { code, .. } = media
            && code.language == "wat"
            && !code.source.is_empty()
        {
            return tradux_core::Lossiness::lossy(
                tradux_core::Cost::LOSSY,
                vec!["compiling WAT text to WASM binary drops comments and formatting"],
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

        if let Some(binary) = &code.binary {
            dst.write_all(binary)?;
            return Ok(());
        }

        if code.language == "wat" {
            let binary = wat::parse_str(&code.source).map_err(|err| {
                tradux_core::Error::encode(
                    WASM_FORMAT.id.clone(),
                    format!("failed to compile WAT to WASM: {err}"),
                )
            })?;
            dst.write_all(&binary)?;
            return Ok(());
        }

        Err(tradux_core::Error::encode(
            WASM_FORMAT.id.clone(),
            format!(
                "cannot encode `{}` code without a binary payload or WAT source",
                code.language
            ),
        ))
    }
}
