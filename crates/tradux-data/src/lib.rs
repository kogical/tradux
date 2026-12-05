//! Structured data format codecs for [Tradux](https://crates.io/crates/tradux).
//!
//! **Status: Alpha.** APIs are unstable and subject to breaking changes.
//!
//! Provides synchronous, pure-Rust, WASM-ready [`tradux_core::Decoder`] and
//! [`tradux_core::Encoder`] implementations for structured data formats:
//!
//! - **JSON** (`json`, `json-decode`, `json-encode`) — [RFC 8259](https://datatracker.ietf.org/doc/html/rfc8259)
//! - **YAML** (`yaml`, `yaml-decode`, `yaml-encode`) — [YAML 1.2.2](https://yaml.org/spec/1.2.2/)
//! - **TOML** (`toml`, `toml-decode`, `toml-encode`) — [TOML v1.0.0](https://toml.io/en/v1.0.0)
//! - **BSON** (`bson`, `bson-decode`, `bson-encode`) — [BSON Spec v1.1](https://bsonspec.org/spec.html)
//! - **CBOR** (`cbor`, `cbor-decode`, `cbor-encode`) — [RFC 8949](https://datatracker.ietf.org/doc/html/rfc8949)
//! - **`MessagePack`** (`msgpack`, `msgpack-decode`, `msgpack-encode`) — [MessagePack Spec](https://github.com/msgpack/msgpack/blob/master/spec.md)
//! - **CSV** (`csv`, `csv-decode`, `csv-encode`) — [RFC 4180](https://datatracker.ietf.org/doc/html/rfc4180)
//! - **Property List** (`plist`, `plist-decode`, `plist-encode`) — [Apple Property List](https://developer.apple.com/library/archive/documentation/General/Reference/InfoPlistKeyReference/Articles/AboutInformationPropertyListFiles.html)
//! - **NBT** (`nbt`, `nbt-decode`, `nbt-encode`) — [Minecraft NBT Format](https://minecraft.wiki/w/NBT_format)
//!
//! Enable `all` to compile every format.

#[cfg(any(feature = "bson-decode", feature = "bson-encode"))]
pub mod bson;
#[cfg(any(feature = "cbor-decode", feature = "cbor-encode"))]
pub mod cbor;
#[cfg(any(feature = "csv-decode", feature = "csv-encode"))]
pub mod csv;
#[cfg(any(feature = "json-decode", feature = "json-encode"))]
pub mod json;
#[cfg(any(feature = "msgpack-decode", feature = "msgpack-encode"))]
pub mod msgpack;
#[cfg(any(feature = "nbt-decode", feature = "nbt-encode"))]
pub mod nbt;
#[cfg(any(feature = "plist-decode", feature = "plist-encode"))]
pub mod plist;
#[cfg(any(feature = "toml-decode", feature = "toml-encode"))]
pub mod toml;
#[cfg(any(
    feature = "json-decode",
    feature = "json-encode",
    feature = "yaml-decode",
    feature = "yaml-encode",
    feature = "toml-decode",
    feature = "toml-encode",
    feature = "bson-decode",
    feature = "bson-encode",
    feature = "cbor-decode",
    feature = "cbor-encode",
    feature = "msgpack-decode",
    feature = "msgpack-encode",
    feature = "csv-decode",
    feature = "csv-encode",
    feature = "plist-decode",
    feature = "plist-encode",
    feature = "nbt-decode",
    feature = "nbt-encode",
))]
mod util;
#[cfg(any(feature = "yaml-decode", feature = "yaml-encode"))]
pub mod yaml;

use tradux_core::Registry;

/// Register all enabled data format decoders and encoders into `registry`.
pub fn register_all(registry: &mut Registry) {
    #[cfg(feature = "json-decode")]
    registry.register_decoder(json::JsonDecoder);
    #[cfg(feature = "json-encode")]
    registry.register_encoder(json::JsonEncoder);

    #[cfg(feature = "yaml-decode")]
    registry.register_decoder(yaml::YamlDecoder);
    #[cfg(feature = "yaml-encode")]
    registry.register_encoder(yaml::YamlEncoder);

    #[cfg(feature = "toml-decode")]
    registry.register_decoder(toml::TomlDecoder);
    #[cfg(feature = "toml-encode")]
    registry.register_encoder(toml::TomlEncoder);

    #[cfg(feature = "bson-decode")]
    registry.register_decoder(bson::BsonDecoder);
    #[cfg(feature = "bson-encode")]
    registry.register_encoder(bson::BsonEncoder);

    #[cfg(feature = "cbor-decode")]
    registry.register_decoder(cbor::CborDecoder);
    #[cfg(feature = "cbor-encode")]
    registry.register_encoder(cbor::CborEncoder);

    #[cfg(feature = "msgpack-decode")]
    registry.register_decoder(msgpack::MsgpackDecoder);
    #[cfg(feature = "msgpack-encode")]
    registry.register_encoder(msgpack::MsgpackEncoder);

    #[cfg(feature = "csv-decode")]
    registry.register_decoder(csv::CsvDecoder);
    #[cfg(feature = "csv-encode")]
    registry.register_encoder(csv::CsvEncoder);

    #[cfg(feature = "plist-decode")]
    registry.register_decoder(plist::PlistDecoder);
    #[cfg(feature = "plist-encode")]
    registry.register_encoder(plist::PlistEncoder);

    #[cfg(feature = "nbt-decode")]
    registry.register_decoder(nbt::NbtDecoder);
    #[cfg(feature = "nbt-encode")]
    registry.register_encoder(nbt::NbtEncoder);

    let _ = registry;
}
