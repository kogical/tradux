# Test suite and CI gates

Verification is the hard part of this project. Writing a handler is easy for an agent, and proving it correct is not. Build this infrastructure **before** mass-producing handlers.

## Correctness tests

- **Convert-there-and-back byte comparison (the core test).** For every pair of enabled formats (A, B) and every file in the sample corpus, run **A → B → A** through the real graph and compare the final bytes with the original bytes. A generated test matrix does this automatically for every format pair, so each new handler is tested against all existing ones without anyone writing pair tests by hand. Each result is classed, from strongest to weakest:
  1. **Byte-identical.** The strongest result. Expected when both formats are lossless, B can represent everything A holds, and A's encoder is deterministic and canonical (for example data formats with stable key order, uncompressed images such as BMP, PCM WAV, tar, stored-only ZIP).
  2. **Fixed point.** Foreign files were written by other tools, so their exact bytes (compression level, metadata order, padding) won't come back. Check instead that `encode(decode(x))` is stable: running the same round trip a second time gives bytes identical to the first. This catches non-determinism and drift.
  3. **Representation-equal.** Decode the original and the round-tripped file and compare the decoded representations exactly (pixel-exact for lossless images, sample-exact for lossless audio, equal value trees for data, same entries and contents for archives).
  4. **Lossy within tolerance.** For lossy formats compare with a metric and a threshold (for example PSNR or SSIM for images, SNR for audio), and require it to stay stable across versions.
  5. **Declared loss.** If B cannot represent something A has (alpha into JPEG, layers into PNG), the test checks that the encoder's declared lossiness predicted it, and that the loss is exactly what was declared and nothing more.

  Anything that should be class 1 or 2 but isn't is a bug. The matrix is written to a **committed report** (a table of pair by class) so regressions show up in review as a diff. Never silently downgrade a pair's class to make a test pass.
- **Round-trip tests** per format and per medium representation.
- **Differential testing in CI only:** run the same inputs through FFmpeg, ImageMagick, pandoc and similar tools and compare. These tools are test oracles, never linked and never shipped.
- **Golden files:** small checked-in expected outputs.
- **Property tests** (`proptest`) on the representations, for example that encoder then decoder is identity for lossless formats.
- **Fuzzing:** each decoder gets a fuzz target. `cargo-fuzz` is a dev tool, not a dependency of the crate.
- **Graph tests:** snapshot the chosen path and cost for a table of (from, to) pairs. Assert that lossy paths cost more, that paths exist for expected pairs, and that a failed step triggers a re-route.
- **WASM runtime tests:** run the suite under `wasm-bindgen-test` (headless browser) or `wasmtime`, not only a compile check. `.cargo/config.toml` already sets `wasm-bindgen-test-runner` as the runner for `wasm32-unknown-unknown`.

## Build and policy gates (every PR)

All of these run in `.github/workflows/ci.yml` and locally via `just ci`.

- No C dependencies (`just no-c-deps`, `scripts/bash/check-no-c-deps.sh`). Exact scan used in the original survey:
  `cargo tree --target wasm32-unknown-unknown -e normal,build --prefix none | awk '{print $1}' | sort -u | grep -E '(-sys$|^cc$|^cmake$|^bindgen$|^pkg-config$|^nasm-rs$)'`
  must be empty after removing the harmless allowlist: `js-sys`, `web-sys`, `linux-raw-sys`, `windows-sys`, `dirs-sys`, `libbz2-rs-sys`, `libz-rs-sys` and `wasm-bindgen*`. The script runs it for the whole workspace, with default and with all features; extra arguments go to `cargo tree`, and `TARGET=<triple>` checks another target.
- `cargo hack check --each-feature --target wasm32-unknown-unknown` (every feature builds alone for WASM; `just check-features`).
- `cargo deny check licenses` using the policy in [licensing.md](licensing.md) (`just deny` runs all cargo-deny checks).
- Native build and tests for the default and `full` feature sets (`just test` runs `--all-features`).
- Formatting, TOML formatting, spelling, clippy with `-D warnings` on native and WASM, rustdoc with `-D warnings`.
- Per-handler similarity review against the GPL reference ([licensing.md](licensing.md)). This one is manual.
