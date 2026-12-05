# Image Test Fixtures Provenance

All test fixtures used by `tradux-images` are **self-generated** programmatically
in the test suite (`tests/matrix.rs` and `tests/features.rs`) under the repository
licence (**MIT OR Apache-2.0**):

- **16×16 RGBA8 synthetic gradient/checkerboard**: generated from deterministic
  arithmetic formulas and encoded via each bidirectional format's encoder (`png`,
  `jpeg`, `gif`, `webp`, `tiff`, `bmp`, `tga`, `pnm`, `farbfeld`, `qoi`, `ico`,
  `icns`, `dds`, `exr`) for the `A → B → A` round-trip matrix.
- **16×16 RGBA16 synthetic ramp**: generated for 16-bit lossless verification
  (`png`, `tiff`, `pnm`, `farbfeld`).
- **8×8 RGBA32F HDR linear-sRGB pattern** (including super-white values `> 1.0`):
  generated for HDR verification (`exr`, `tiff`, `dds`).
- **2-frame animated 16×16 GIF** (delays `100 ms` and `200 ms`, infinite loop):
  generated for animation frame/delay/loop preservation tests.
- **PNG with ICC profile, DPI (`300.0`), and textual metadata**: generated for
  colour-space, physical-resolution, and `AnonymizePolicy` tests.
- **Minimal 2×2 uncompressed PSD**: constructed directly from the public Adobe
  Photoshop File Formats Specification (`8BPS` header + planar RGBA8 payload).
- **Minimal 16×16 SVG**: authored inline XML (`<svg>` with solid `<rect>`).
- **Minimal 1×1 JPEG XL codestream**: constructed from ISO/IEC 18181-1 bare
  codestream syntax for `JxlDecoder` verification.
