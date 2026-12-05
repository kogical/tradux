# Streaming, async and threading

## Streaming approach

Stream **only where the format is naturally sequential**. Do not force it elsewhere.

| Medium | Streaming |
|---|---|
| Audio | Yes: iterator or stream of PCM chunks |
| Archive | Yes: entry by entry |
| Data | Optional: event or visitor style |
| Image | Mostly no. Whole buffer first, row or tile iterators later. |
| Video | Yes, when it is added |

Many formats cannot stream: ZIP keeps its index at the end, MP4 often has `moov` at the end, PDF and TIFF need random access, progressive JPEG needs the whole file. So the input abstraction should be `Read + Seek` (or an in-memory buffer), not just `Read`. Start with whole-value versions and add streaming per medium behind the same traits.

## Sync codecs, async orchestration

Most of the permissive crates are synchronous. Recommended (can change, unlike tokio itself): **synchronous codec crates**, with **tokio in the orchestration layer and the public async API**. Keeping codec crates free of a tokio dependency makes them easier to test and reuse, but a codec that benefits from native async I/O may depend on tokio.

## Tokio (required)

**The async runtime must be tokio**, on native and in WASM. Concretely:

- The public async API is built on **tokio's I/O traits** (`tokio::io::AsyncRead`, `AsyncWrite`, `AsyncSeek`), so callers use tokio types directly.
- Use tokio for job scheduling, pipelines (decode, adapt, encode as stages connected by channels) and bounded backpressure.
- On native: multi-thread runtime, with `spawn_blocking` and/or `rayon` for CPU-bound codec work.
- **WASM caveat.** Verified 2026-12-05 against tokio's crate docs (`master`): all WASM targets build with only `sync`, `macros`, `io-util`, `rt` and `time`; any other feature (including `full`, `rt-multi-thread`, `fs`, `net`) fails to compile. Some operations under those features panic where unsupported: **timers panic** on targets that cannot block the thread (which includes `wasm32-unknown-unknown`), an indefinitely idle runtime panics, and `spawn_blocking` panics without threads. WASM support is still experimental and may change. Gate all tokio use behind `cfg` and keep the pipeline code written so it degrades to a single-threaded (current-thread) executor.
- The workspace pins tokio in `[workspace.dependencies]` with only `rt`, `sync`, `macros`, `io-util`; native-only features go under a `cfg(not(target_family = "wasm"))` dependency. `.clippy.toml` disallows `tokio::task::spawn_blocking` (add `tokio::time::sleep` once tokio `time` is enabled) (plus `std::thread::spawn`, `Instant::now`, `SystemTime::now`) so WASM-unsafe calls need an explicit, cfg-gated `#[expect]`.

## Multithreading

- Native: parallelise **across files and jobs** first (easy, safe). Then within a codec where it is natural (tiles, independent chunks) using `rayon`.
- **WASM: web workers (decided).** `std::thread` is unavailable on `wasm32-unknown-unknown`, so parallelism on the web means a **pool of web workers, each running its own wasm instance** and handling separate jobs. This is also how the reference site works (per-handler workers). It needs no SharedArrayBuffer, no COOP/COEP headers and no nightly `build-std`, which keeps the crate easy to embed in any website (and is why the toolchain is plain stable).
  - The unit of parallelism is the **job** (one file, or one stage of a pipeline), not threads inside a codec. Workers talk to the main thread by message passing; large buffers are transferred, not copied.
  - The orchestration layer needs a small **worker-pool abstraction** with two backends: tokio tasks and `rayon` on native, and a web-worker pool on WASM (for example via `wasm-bindgen` and a worker script). Codec crates never know which one they run on.
  - Handlers must be **`Send`-free where possible and self-contained** (all state serialisable or rebuilt inside the worker), so a job can be handed to a worker by value. Avoid global mutable state.
  - Shared-memory threading (`wasm-bindgen-rayon`) is **not** planned. It could be added later behind an optional feature.
- Keep thread use behind a feature (`parallel`) so single-threaded WASM builds stay simple.
