# The reference project (orientation only)

https://github.com/p2r3/convert, GPL-2.0-or-later. **Ideas only, never code**: see [licensing.md](licensing.md).

From its README and `package.json` (verified):

- Browser-based, runs everything client-side. Handlers implement `FormatHandler` (declares `supportedFormats` with `from`/`to`/`lossless`, plus `init()` and `doConvert()`).
- About 90 handlers and **212 statically defined formats**. FFmpeg and ImageMagick additionally enumerate their formats dynamically at runtime, so the real total is several hundred.
- A graph of formats with a priority queue chooses the cheapest path, with penalties for lossy conversions, category changes (image, video, audio, text, document) and a wildcard "ANY" node. Failed steps are recorded as dead ends and the search reruns.
- Tools wrapped include FFmpeg, ImageMagick, pandoc, typst, mupdf, pdf.js, 7-zip, sqlite, clang, libopenmpt, espeak-ng and many one-off game and file-format handlers (Minecraft, Terraria, Opus Magnum and others).
- It already has an Electron desktop build (`desktop:*` scripts).
- It uses per-handler web workers for parallelism, the model Tradux also follows on WASM ([async-and-threading.md](async-and-threading.md#multithreading)).
