# Licensing

Tradux is licensed **MIT OR Apache-2.0** (`LICENSE-MIT`, `LICENSE-APACHE`).

## Licence boundary with the reference project (read this first)

The reference project (https://github.com/p2r3/convert) is **GPL-2.0-or-later** (verified in its LICENSE and `package.json`). Ours is Apache-2.0 OR MIT. Therefore:

- **Do not copy, port, translate or paraphrase any code** from that repo: its handlers, `Formats.ts`, `TraversionGraph.ts`, cost tables, or UI. Do not read its handler source as a basis for implementing a format.
- **Ideas are fine:** a graph of formats, weighted shortest-path search, penalties for lossy and cross-medium steps, retrying with a different path when a step fails at runtime. Design our own cost model and tune it ourselves.
- Facts are fine: MIME types, extensions, public format specifications.
- Implement each format from its **public spec, crate documentation and sample files** (clean-room). If an agent recalls GPL code for a format, it must not reproduce it. Reviewers should check handler PRs for suspicious similarity.
- Dependencies must be permissive (below). Never link GPL, AGPL or LGPL code.

## Dependency licence policy

Enforced by `.deny.toml` (`just deny`).

- **Allow:** MIT, Apache-2.0 (including LLVM exception), BSD-2/3, ISC, Zlib, Unlicense, CC0. (`.deny.toml` also allows MIT-0 and Unicode-3.0, which common Rust crates such as `unicode-ident` use; both are permissive.)
- **MPL-2.0: allowed per crate, never globally** (decided 2026-12-05). MPL is file-level copyleft: depending on it from an MIT or Apache crate is fine, and only modified MPL files must be shared. Known MPL crates: `symphonia` (the only pure-Rust decoder suite for MP3, AAC, ALAC and others), `avif-parse`, `epub-builder`, `webm`, `vpx`. Rules:
  1. Use MPL crates **unmodified from crates.io**. Never vendor, copy or `[patch]` MPL files into this repo; if a patch is unavoidable, the patched files are published under MPL-2.0.
  2. Each MPL crate gets its own entry in `.deny.toml` `[licenses] exceptions` with a reason, e.g. `{ crate = "symphonia", allow = ["MPL-2.0"] }  # only pure-Rust MP3/AAC decoder`. `MPL-2.0` is deliberately **not** in the global `allow` list, so a new MPL dependency fails `just deny` until someone approves it in review.
  3. Reject crates licensed `MPL-2.0-no-copyleft-exception` ("Incompatible With Secondary Licenses"); they cannot be combined with GPL code downstream.
  4. MPL crates only sit behind their format features (`mp3`, `aac`, ...), never in `tradux-core` or the facade's mandatory dependencies, so users who must avoid MPL can leave those features off.
  5. List every feature that pulls in MPL code in the README's licence section.
  What users owe: whoever distributes a binary or `.wasm` containing MPL code must tell recipients where its source is (crates.io suffices) and keep its licence notice.
- **Deny:** GPL, AGPL, LGPL (static link issues).
- **Known traps found:** `imagequant` (GPL-3.0-or-later), `epub` (GPL-3.0-or-later), `mupdf` (AGPL), espeak-ng (GPL-3), pandoc (GPL), GPL builds of FFmpeg. Also `unrar`-style crates wrap proprietary-licence code. The crates among these are listed in `.deny.toml` `[bans] deny`.
