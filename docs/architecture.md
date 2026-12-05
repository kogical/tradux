# Architecture: hub-and-spoke

Every format gets one **decoder** (format to universal representation) and one **encoder** (universal representation to format). Conversion is decode, then (optional adapters), then encode. This needs about 2N codecs for N formats, not N² pair converters.

## Universal representations ("media types")

| Medium | Representation | Notes |
|---|---|---|
| **Data** | `DataValue`: null, bool, int (`i128`), float (`f64`), string, bytes, array, **ordered** map (`Vec<(DataValue, DataValue)>`) with arbitrary `DataValue` keys. | Not a `HashMap`: key order must survive, and CBOR, MessagePack and NBT allow non-string keys. |
| **Image** | `Image` with typed `PixelData` (`U8`, `U16`, `F32`), `SampleType`, `ChannelLayout` (`Gray`, `GrayAlpha`, `Rgb`, `Rgba`), `ColorSpace` (`Srgb`, `LinearSrgb`, `DisplayP3`, `Rec2020Pq`, `Rec2020Hlg`, `Icc(Vec<u8>)`), `AlphaMode` (`Straight`, `Premultiplied`), EXIF `Orientation` (1-8), `frames: Vec<ImageFrame>` (with `delay_ms`, `x_offset`, `y_offset`), `loop_count`, plus optional `dpi` and `thumbnail`. | HDR-capable without inflating 8-bit SDR images 4x. Palette and CMYK inputs are decoded into `ChannelLayout` + `ColorSpace`; layered formats flatten on decode unless an explicit layered representation is added later. |
| **Audio** | `Audio`: planar 32-bit float PCM (`sample_rate: u32`, `channel_config: ChannelConfig`, `channels: Vec<Vec<f32>>`) with interleaved `i16`/`f32` conversion helpers. | Planar `f32` avoids sample-type proliferation across DSP/resampling and codecs. |
| **SymbolicAudio** | `SymbolicAudio`: `ticks_per_beat: u16`, `tracks: Vec<MidiTrack>` with delta-timed typed `MidiEvent`s (`NoteOn`, `NoteOff`, `ProgramChange`, `ControlChange`, `PitchBend`, `PolyAftertouch`, `ChannelAftertouch`, `Tempo`, `TimeSignature`, `TrackName`, `Text`, `EndOfTrack`, `Meta`, `SysEx`). | Separate from sampled `Audio`. MIDI-to-audio is an explicit synthesis adapter. |
| **Archive** | `Archive`: ordered `entries: Vec<ArchiveEntry>` with `path`, `kind` (`File`, `Directory`, `Symlink`), `data`, and optional `mode`, `mtime`, `uid`, `gid`, `uname`, `gname`, `link_target`. | Per-entry ownership and `mtime` fields participate in unified `Pii` anonymisation. |
| **Document** | `Document`: semantic AST (`title`, `blocks: Vec<Block>` with `Heading`, `Paragraph`, `CodeBlock`, `BlockQuote`, `List`, `Table`, `ThematicBreak`, `Image`, `Raw`; `Inline` with `Text`, `Emphasis`, `Strong`, `Strikethrough`, `Code`, `Link`, `Image`, `SoftBreak`, `HardBreak`). | Covers Markdown, HTML, DOCX, Typst and similar semantic document formats. |
| **Spreadsheet** | `Spreadsheet`: `sheets: Vec<Sheet>`, row-major `CellValue` (`Empty`, `Bool`, `Int`, `Float`, `String`, `Formula { expression, cached }`). | Keeps tabular workbooks (XLSX, ODS, CSV) first-class without shoehorning them into semantic prose. |
| **FixedLayout** | `FixedDocument`: `pages: Vec<FixedPage>` (`width_pt`, `height_pt`, `text`, `runs: Vec<FixedTextRun>`, `images: Vec<FixedImage>`) plus optional `raw_pdf: Option<Vec<u8>>`. | Separate from semantic `Document`. PDF-to-Markdown is a lossy extraction adapter; `raw_pdf` is stripped under `Opaque` anonymisation. |
| **Font** | `Font`: `raw_sfnt: Vec<u8>` plus optional parsed metadata (`family`, `subfamily`, `units_per_em`, `glyph_count`, `format_hint`). | Covers TTF, OTF, WOFF, and WOFF2 transcoding around canonical SFNT tables. |
| **Mesh3d** | `Mesh3d`: `meshes: Vec<Mesh>` (`name`, `positions`, `normals`, `uvs`, `indices`, `material_index`) and `materials: Vec<Material3d>` (`name`, `base_color`, `metallic`, `roughness`). | Covers OBJ, STL, PLY, glTF/GLB and similar indexed triangle scenes. |
| **Code** | `Code`: `language: String`, `source: String`, `binary: Option<Vec<u8>>`. | Covers WAT/WASM and text/binary code representations. |
| **Video** | Container of image-frame stream(s), audio track(s) and subtitles. | **Deferred.** No permissive pure-Rust video stack at FFmpeg's scale. AV1 is the realistic path. |
| **Other** | `Media::Opaque { medium: &'static str, payload: Vec<u8>, metadata }` for `Medium::Other(&'static str)`. | Open-ended extension point for niche or game formats. |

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
