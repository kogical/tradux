# Data Format Test Fixtures

All sample files in this directory are **self-generated** for Tradux's M1 data
format test suite and are licensed under **MIT OR Apache-2.0** (matching the
repository licence).

| File | Format | Provenance | Licence |
| --- | --- | --- | --- |
| `sample.json` | JSON (RFC 8259) | Self-generated canonical structured record | MIT OR Apache-2.0 |
| `sample.yaml` | YAML 1.2.2 | Self-generated canonical structured record | MIT OR Apache-2.0 |
| `sample.toml` | TOML 1.0 | Self-generated canonical structured record | MIT OR Apache-2.0 |
| `sample.bson` | BSON 1.1 | Self-generated from canonical record via `bson` | MIT OR Apache-2.0 |
| `sample.cbor` | CBOR (RFC 8949) | Self-generated from canonical record via `ciborium` | MIT OR Apache-2.0 |
| `sample.msgpack` | MessagePack | Self-generated from canonical record via `rmp-serde` | MIT OR Apache-2.0 |
| `sample.csv` | CSV (RFC 4180) | Self-generated tabular dataset | MIT OR Apache-2.0 |
| `sample.plist` | Apple Property List (XML) | Self-generated canonical structured record | MIT OR Apache-2.0 |
| `sample.nbt` | Minecraft NBT | Self-generated compound record via `fastnbt` | MIT OR Apache-2.0 |
