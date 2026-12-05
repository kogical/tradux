//! Source and compiled code format handlers for Tradux.
//!
//! Currently supports WebAssembly Text Format (WAT) and WebAssembly Binary
//! Format (WASM) via [`tradux_core::Media::Code`]:
//!
//! - **WAT** (`wat`, `wat-decode`, `wat-encode`): implemented from the
//!   [WebAssembly Core Specification — Text Format](https://webassembly.github.io/spec/core/text/index.html).
//! - **WASM** (`wasm`, `wasm-decode`, `wasm-encode`): implemented from the
//!   [WebAssembly Core Specification — Binary Format](https://webassembly.github.io/spec/core/binary/index.html).

#[cfg(any(feature = "wasm-decode", feature = "wasm-encode"))]
pub mod wasm_codec;
#[cfg(any(feature = "wat-decode", feature = "wat-encode"))]
pub mod wat_codec;

use tradux_core::Registry;

#[cfg(feature = "wasm-decode")]
pub use wasm_codec::WasmDecoder;
#[cfg(feature = "wasm-encode")]
pub use wasm_codec::WasmEncoder;
#[cfg(feature = "wat-decode")]
pub use wat_codec::WatDecoder;
#[cfg(feature = "wat-encode")]
pub use wat_codec::WatEncoder;

/// Register all enabled code decoders and encoders with `registry`.
pub fn register_all(registry: &mut Registry) {
    #[cfg(feature = "wat-decode")]
    registry.register_decoder(WatDecoder);
    #[cfg(feature = "wat-encode")]
    registry.register_encoder(WatEncoder);
    #[cfg(feature = "wasm-decode")]
    registry.register_decoder(WasmDecoder);
    #[cfg(feature = "wasm-encode")]
    registry.register_encoder(WasmEncoder);

    let _ = registry;
}
