# Architecture: hub-and-spoke

Every format gets one **decoder** (format to universal representation) and one **encoder** (universal representation to format). Conversion is decode, then (optional adapters), then encode. This needs about 2N codecs for N formats, not N² pair converters.

## Universal representations ("media types")

| Medium | Representation | Notes |
|---|---|---|
| **Image** | Pixel buffer(s) with explicit sample type (`U8`, `U16`, `F32`), channel layout (Gray, GrayAlpha, RGB, RGBA), colour space (sRGB, Display P3, Rec.2020 with PQ or HLG, or an ICC blob), alpha mode (straight or premultiplied), orientation. Animation = list of frames with delays. | Must be HDR-capable. A single f32 RGBA format is simplest but makes ordinary 8-bit images 4x larger, so keep the enum. Palette, CMYK and layered formats (PSD, XCF, EXR) need an explicit decision: flatten or keep layers. |
| **Audio** | Planar PCM in chunks (f32 or an enum of sample types), sample rate, channel layout, tags. | MIDI and tracker modules are **symbolic**, not sampled: separate representation. MIDI to audio is a synthesis adapter. |
| **Data** | A value tree: null, bool, int (i64/i128), float, string, bytes, array, **ordered** map with `Value` keys. | Not a `HashMap`: key order must survive, and CBOR, MessagePack and NBT allow non-string keys. NBT has typed arrays. TOML has datetimes. YAML comments and anchors are lost. Consider the serde data model and `serde-transcode` (from memory, verify). |
| **Archive** | Entries: path, mode, mtime, byte stream. | Streams entry by entry. |
| **Document** | Semantic AST (blocks and inlines, in the style of a document-conversion AST) for Markdown, HTML, DOCX, Typst and the like. | Fixed-layout formats (PDF) are a **separate** representation. PDF to Markdown is lossy extraction, so the edge between them carries a high cost. |
| **Video** | Container of image-frame stream(s), audio track(s) and subtitles. | **Deferred.** No permissive pure-Rust video stack at FFmpeg's scale. AV1 is the realistic path. |
| **Other** | Fonts, 3D meshes, WASM/WAT, source code, game formats. | Add representations as needed. |

## Rules for the representations

- Each representation must be a **superset** of what its formats can carry. PNG to JPEG drops alpha: the image keeps it, and the JPEG encoder decides what to do.
- **Encoders declare lossiness / unsupported features** so the graph can price paths (for example a lossy multiplier).
- **Metadata travels in a side bag** (EXIF, XMP, IPTC, ICC, ID3, document properties, and similar), supporting both structured key/value entries and raw binary blobs so lossless round-trips preserve opaque chunks.
- **Unified metadata stripping / anonymisation.** Callers must be able to route any conversion (across all media, or per medium) through a configurable anonymisation stage that strips metadata before encoding. Provide ergonomic high-level presets alongside fine-grained overrides:
  - `All` — strip all non-essential metadata.
  - `Pii` — strip personally identifying fields (GPS coordinates, author/artist/owner, device/camera serial numbers, timestamps, user comments, creator/producer/software tags, archive UID/GID/usernames).
  - `Sizing` — strip physical sizing, DPI/resolution hints, thumbnails/embedded previews, and layout/page hints where safe.
  - Custom / per-key or per-chunk rules — allow callers to explicitly keep or drop specific tags (for example keeping ICC colour profiles or EXIF orientation so images still render correctly, while stripping everything else).
  - Because `Metadata` lives on every `Media` variant, one unified anonymisation mechanism can handle common side-bag categories across all media, with medium-specific hooks for embedded metadata (such as EXIF sub-tags, archive entry ownership/mtimes, or PDF/DOCX document properties).
- **Cross-medium jumps are explicit adapters** (rasterise text, render a spectrogram, synthesise MIDI). Keep them separate from codecs and optional.
- Avoid copying large buffers (`Arc`, `Bytes`, `Cow`).

## Starting trait shape (sketch, not final)

```rust
enum Media { Image(Image), Audio(Audio), Data(Value), Archive(Archive), Document(Doc) }

trait Decoder { fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media>; }
trait Encoder {
    fn encode(&self, m: &Media, dst: &mut dyn Write) -> Result<()>;
    fn lossiness(&self, m: &Media) -> Cost;
}
```

A registry is built at runtime from whichever handlers are compiled in. The conversion graph is computed from that registry, so formats that exist only through a feature simply don't appear.

The graph picks the cheapest path by weighted shortest-path search, pricing lossy and cross-medium steps higher, and re-routes when a step fails at runtime. These are ideas the reference project also uses; the cost model is our own ([licensing.md](licensing.md)).
