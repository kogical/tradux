//! Internal SFNT (TrueType / OpenType) parsing, validation, and minimal table synthesis.
//!
//! References:
//! - OpenType specification: <https://learn.microsoft.com/en-us/typography/opentype/spec/otff>

#[cfg(any(
    feature = "ttf-decode",
    feature = "ttf-encode",
    feature = "otf-decode",
    feature = "otf-encode",
    feature = "woff-decode",
    feature = "woff-encode",
    feature = "woff2-decode",
    feature = "woff2-encode",
))]
use tradux_core::Error;
#[cfg(any(
    feature = "ttf-decode",
    feature = "ttf-encode",
    feature = "otf-decode",
    feature = "otf-encode",
    feature = "woff-decode",
    feature = "woff-encode",
    feature = "woff2-decode",
    feature = "woff2-encode",
))]
use tradux_core::Result;

/// TrueType outline SFNT version (`0x0001_0000`).
#[cfg(any(
    feature = "ttf-decode",
    feature = "ttf-encode",
    feature = "otf-decode",
    feature = "otf-encode",
    feature = "woff-decode",
    feature = "woff-encode",
    feature = "woff2-decode",
    feature = "woff2-encode",
    feature = "bdf-decode",
))]
pub(crate) const SFNT_VERSION_TRUETYPE: u32 = 0x0001_0000;

/// OpenType CFF/CFF2 outline SFNT version (`"OTTO"`).
#[cfg(any(
    feature = "ttf-decode",
    feature = "ttf-encode",
    feature = "otf-decode",
    feature = "otf-encode",
    feature = "woff-decode",
    feature = "woff-encode",
    feature = "woff2-decode",
    feature = "woff2-encode",
))]
pub(crate) const SFNT_VERSION_OTTO: u32 = u32::from_be_bytes(*b"OTTO");

/// Apple TrueType SFNT version (`"true"`).
#[cfg(any(
    feature = "ttf-decode",
    feature = "ttf-encode",
    feature = "otf-decode",
    feature = "otf-encode",
    feature = "woff-decode",
    feature = "woff-encode",
    feature = "woff2-decode",
    feature = "woff2-encode",
))]
pub(crate) const SFNT_VERSION_TRUE: u32 = u32::from_be_bytes(*b"true");

/// Apple PostScript Type 1 SFNT version (`"typ1"`).
#[cfg(any(
    feature = "ttf-decode",
    feature = "ttf-encode",
    feature = "otf-decode",
    feature = "otf-encode",
    feature = "woff-decode",
    feature = "woff-encode",
    feature = "woff2-decode",
    feature = "woff2-encode",
))]
pub(crate) const SFNT_VERSION_TYP1: u32 = u32::from_be_bytes(*b"typ1");

/// Check whether a 4-byte SFNT `sfntVersion` tag is recognised.
#[cfg(any(
    feature = "ttf-decode",
    feature = "ttf-encode",
    feature = "otf-decode",
    feature = "otf-encode",
    feature = "woff-decode",
    feature = "woff-encode",
    feature = "woff2-decode",
    feature = "woff2-encode",
))]
#[must_use]
pub(crate) const fn is_valid_sfnt_version(version: u32) -> bool {
    matches!(
        version,
        SFNT_VERSION_TRUETYPE | SFNT_VERSION_OTTO | SFNT_VERSION_TRUE | SFNT_VERSION_TYP1
    )
}

/// A single SFNT table directory record and its borrowed payload slice.
#[cfg(any(feature = "woff-encode", feature = "woff2-encode"))]
#[cfg_attr(
    not(feature = "woff-encode"),
    expect(
        dead_code,
        reason = "woff2-encode validates SFNT directory bounds without reading individual table fields"
    )
)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct SfntTable<'a> {
    pub(crate) tag: [u8; 4],
    pub(crate) checksum: u32,
    pub(crate) data: &'a [u8],
}

/// Parsed SFNT offset table and validated table directory entries.
#[cfg(any(feature = "woff-encode", feature = "woff2-encode"))]
#[cfg_attr(
    not(feature = "woff-encode"),
    expect(
        dead_code,
        reason = "woff2-encode validates SFNT directory bounds without reading individual directory fields"
    )
)]
#[derive(Debug)]
pub(crate) struct SfntDirectory<'a> {
    pub(crate) version: u32,
    pub(crate) tables: Vec<SfntTable<'a>>,
}

/// Parse and bounds-check an SFNT offset table and all table directory records.
#[cfg(any(feature = "woff-encode", feature = "woff2-encode"))]
pub(crate) fn parse_sfnt_directory<'a>(
    data: &'a [u8],
    format_id: &'static str,
) -> Result<SfntDirectory<'a>> {
    if data.len() < 12 {
        return Err(Error::encode(
            format_id,
            "SFNT payload shorter than 12-byte offset table",
        ));
    }
    let version = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
    if !is_valid_sfnt_version(version) {
        return Err(Error::encode(
            format_id,
            format!("unrecognised SFNT version 0x{version:08X}"),
        ));
    }
    let num_tables = usize::from(u16::from_be_bytes([data[4], data[5]]));
    if num_tables == 0 {
        return Err(Error::encode(format_id, "SFNT has zero tables"));
    }
    let dir_end = 12usize
        .checked_add(
            num_tables
                .checked_mul(16)
                .ok_or_else(|| Error::encode(format_id, "SFNT table count overflow"))?,
        )
        .ok_or_else(|| Error::encode(format_id, "SFNT directory size overflow"))?;
    if data.len() < dir_end {
        return Err(Error::encode(
            format_id,
            "SFNT truncated inside table directory",
        ));
    }

    let mut tables = Vec::with_capacity(num_tables);
    for i in 0..num_tables {
        let base = 12 + i * 16;
        let tag = [data[base], data[base + 1], data[base + 2], data[base + 3]];
        let checksum = u32::from_be_bytes([
            data[base + 4],
            data[base + 5],
            data[base + 6],
            data[base + 7],
        ]);
        let offset = usize::try_from(u32::from_be_bytes([
            data[base + 8],
            data[base + 9],
            data[base + 10],
            data[base + 11],
        ]))
        .map_err(|_| Error::encode(format_id, "SFNT table offset exceeds addressable memory"))?;
        let length = usize::try_from(u32::from_be_bytes([
            data[base + 12],
            data[base + 13],
            data[base + 14],
            data[base + 15],
        ]))
        .map_err(|_| Error::encode(format_id, "SFNT table length exceeds addressable memory"))?;
        let end = offset
            .checked_add(length)
            .ok_or_else(|| Error::encode(format_id, "SFNT table range overflow"))?;
        if end > data.len() {
            return Err(Error::encode(
                format_id,
                "SFNT table extends past end of payload",
            ));
        }
        tables.push(SfntTable {
            tag,
            checksum,
            data: &data[offset..end],
        });
    }

    Ok(SfntDirectory { version, tables })
}

/// Extract `(major, minor)` font revision from the SFNT `head` table if present.
#[cfg(feature = "woff-encode")]
#[must_use]
pub(crate) fn extract_head_revision(tables: &[SfntTable<'_>]) -> (u16, u16) {
    for table in tables {
        if &table.tag == b"head" && table.data.len() >= 8 {
            let major = u16::from_be_bytes([table.data[4], table.data[5]]);
            let minor = u16::from_be_bytes([table.data[6], table.data[7]]);
            return (major, minor);
        }
    }
    (0, 0)
}

/// Validate SFNT bytes and extract universal [`tradux_core::Font`] metadata using `read-fonts`.
#[cfg(any(
    feature = "ttf-decode",
    feature = "otf-decode",
    feature = "woff-decode",
    feature = "woff2-decode",
))]
pub(crate) fn parse_font_from_sfnt(
    raw_sfnt: Vec<u8>,
    format_id: &'static str,
    hint: Option<tradux_core::FontFormat>,
) -> Result<tradux_core::Font> {
    use read_fonts::FontRef;
    use read_fonts::TableProvider;

    if raw_sfnt.len() < 12 {
        return Err(Error::decode(
            format_id,
            "input shorter than 12-byte SFNT header",
        ));
    }
    let version = u32::from_be_bytes([raw_sfnt[0], raw_sfnt[1], raw_sfnt[2], raw_sfnt[3]]);
    if !is_valid_sfnt_version(version) {
        return Err(Error::decode(
            format_id,
            format!("unrecognised SFNT magic 0x{version:08X}"),
        ));
    }

    let font_ref = FontRef::new(&raw_sfnt)
        .map_err(|err| Error::decode(format_id, format!("invalid SFNT structure: {err}")))?;

    let head = font_ref.head().map_err(|err| {
        Error::decode(format_id, format!("missing or invalid `head` table: {err}"))
    })?;
    let maxp = font_ref.maxp().map_err(|err| {
        Error::decode(format_id, format!("missing or invalid `maxp` table: {err}"))
    })?;

    let units_per_em = head.units_per_em();
    let glyph_count = maxp.num_glyphs();
    let (family, subfamily) = extract_names(&font_ref);

    let mut font = tradux_core::Font::new(raw_sfnt);
    font.family = family;
    font.subfamily = subfamily;
    font.units_per_em = Some(units_per_em);
    font.glyph_count = Some(glyph_count);
    font.format_hint = hint;
    Ok(font)
}

/// Validate that `raw_sfnt` is a well-formed SFNT payload before writing it out.
#[cfg(any(feature = "ttf-encode", feature = "otf-encode"))]
pub(crate) fn validate_sfnt_for_encode(raw_sfnt: &[u8], format_id: &'static str) -> Result<()> {
    use read_fonts::FontRef;
    use read_fonts::TableProvider;

    if raw_sfnt.len() < 12 {
        return Err(Error::encode(
            format_id,
            "Font.raw_sfnt is shorter than 12-byte SFNT header",
        ));
    }
    let version = u32::from_be_bytes([raw_sfnt[0], raw_sfnt[1], raw_sfnt[2], raw_sfnt[3]]);
    if !is_valid_sfnt_version(version) {
        return Err(Error::encode(
            format_id,
            format!("Font.raw_sfnt has unrecognised SFNT magic 0x{version:08X}"),
        ));
    }
    let font_ref = FontRef::new(raw_sfnt)
        .map_err(|err| Error::encode(format_id, format!("invalid SFNT structure: {err}")))?;
    font_ref.head().map_err(|err| {
        Error::encode(format_id, format!("missing or invalid `head` table: {err}"))
    })?;
    font_ref.maxp().map_err(|err| {
        Error::encode(format_id, format!("missing or invalid `maxp` table: {err}"))
    })?;
    Ok(())
}

/// Extract `(family, subfamily)` strings from the SFNT `name` table.
#[cfg(any(
    feature = "ttf-decode",
    feature = "otf-decode",
    feature = "woff-decode",
    feature = "woff2-decode",
))]
fn extract_names(font_ref: &read_fonts::FontRef<'_>) -> (Option<String>, Option<String>) {
    use read_fonts::TableProvider;
    use read_fonts::types::NameId;

    let Ok(name_table) = font_ref.name() else {
        return (None, None);
    };

    let family = find_name_string(&name_table, NameId::TYPOGRAPHIC_FAMILY_NAME)
        .or_else(|| find_name_string(&name_table, NameId::FAMILY_NAME));
    let subfamily = find_name_string(&name_table, NameId::TYPOGRAPHIC_SUBFAMILY_NAME)
        .or_else(|| find_name_string(&name_table, NameId::SUBFAMILY_NAME));
    (family, subfamily)
}

#[cfg(any(
    feature = "ttf-decode",
    feature = "otf-decode",
    feature = "woff-decode",
    feature = "woff2-decode",
))]
fn find_name_string(
    name_table: &read_fonts::tables::name::Name<'_>,
    target_id: read_fonts::types::NameId,
) -> Option<String> {
    let string_data = name_table.string_data();
    // Prefer Windows Unicode BMP (platform 3, encoding 1), then Unicode (platform 0), then any decodable record.
    let mut best: Option<(u8, String)> = None;
    for record in name_table.name_record() {
        if record.name_id() != target_id {
            continue;
        }
        let Ok(name_str) = record.string(string_data) else {
            continue;
        };
        let value: String = name_str.chars().collect();
        if value.is_empty() {
            continue;
        }
        let priority = match (record.platform_id(), record.encoding_id()) {
            (3, 1 | 10) => 0,
            (0, _) => 1,
            (1, 0) => 2,
            _ => 3,
        };
        if best.as_ref().is_none_or(|(p, _)| priority < *p) {
            best = Some((priority, value));
        }
    }
    best.map(|(_, s)| s)
}

/// Compute an OpenType SFNT table checksum (sum of big-endian `u32` words, zero-padded).
#[cfg(feature = "bdf-decode")]
#[must_use]
pub(crate) fn sfnt_table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let (chunks, rem) = data.as_chunks::<4>();
    for chunk in chunks {
        sum = sum.wrapping_add(u32::from_be_bytes(*chunk));
    }
    if !rem.is_empty() {
        let mut tail = [0u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

/// A simple rectangular contour in font design units (y-up) for TrueType `glyf` synthesis.
#[cfg(feature = "bdf-decode")]
#[derive(Debug, Clone, Copy)]
pub(crate) struct GlyphRect {
    pub(crate) x_min: i16,
    pub(crate) y_min: i16,
    pub(crate) x_max: i16,
    pub(crate) y_max: i16,
}

/// Specification for a single glyph in [`MinimalSfntSpec`].
#[cfg(feature = "bdf-decode")]
#[derive(Debug, Clone)]
pub(crate) struct MinimalGlyphSpec {
    /// Unicode code point (BMP `0x0000..=0xFFFE`), or `None` for `.notdef`.
    pub(crate) codepoint: Option<u16>,
    /// Horizontal advance width in font design units.
    pub(crate) advance_width: u16,
    /// Left side bearing in font design units.
    pub(crate) lsb: i16,
    /// Rectangular outline contours (empty for blank glyphs).
    pub(crate) rects: Vec<GlyphRect>,
}

/// Specification for synthesising a minimal, standards-compliant TrueType SFNT binary.
#[cfg(feature = "bdf-decode")]
#[derive(Debug, Clone)]
pub(crate) struct MinimalSfntSpec {
    pub(crate) family: String,
    pub(crate) subfamily: String,
    pub(crate) units_per_em: u16,
    pub(crate) ascender: i16,
    pub(crate) descender: i16,
    /// Glyphs starting with glyph 0 (`.notdef`).
    pub(crate) glyphs: Vec<MinimalGlyphSpec>,
}

/// Build a minimal, spec-compliant TrueType SFNT binary with valid table checksums and
/// `head.checkSumAdjustment`.
#[cfg(feature = "bdf-decode")]
#[must_use]
pub(crate) fn build_minimal_sfnt(spec: &MinimalSfntSpec) -> Vec<u8> {
    let glyphs: &[MinimalGlyphSpec] = if spec.glyphs.is_empty() {
        &[MinimalGlyphSpec {
            codepoint: None,
            advance_width: spec.units_per_em / 2,
            lsb: 0,
            rects: Vec::new(),
        }]
    } else {
        &spec.glyphs
    };

    let num_glyphs = u16::try_from(glyphs.len()).unwrap_or(u16::MAX);
    let glyph_slice = &glyphs[..usize::from(num_glyphs)];

    let (glyf, glyph_locations, max_points, max_contours, global_bbox) =
        build_glyf_and_locations(glyph_slice);
    let max_advance = glyph_slice
        .iter()
        .map(|g| g.advance_width)
        .max()
        .unwrap_or(spec.units_per_em / 2);

    let os2 = build_os2_table(spec, glyph_slice);
    let cmap = build_cmap_format4(glyph_slice);
    let head = build_head_table(spec.units_per_em, global_bbox);
    let hhea = build_hhea_table(spec.ascender, spec.descender, max_advance, num_glyphs);
    let hmtx = build_hmtx_table(glyph_slice);
    let maxp = build_maxp_table(num_glyphs, max_points, max_contours);
    let name = build_name_table(&spec.family, &spec.subfamily);
    let post = build_post_table();

    // Tables MUST be sorted by 4-byte ASCII tag.
    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"OS/2", os2),
        (*b"cmap", cmap),
        (*b"glyf", glyf),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", hmtx),
        (0x6C6F_6361_u32.to_be_bytes(), glyph_locations),
        (*b"maxp", maxp),
        (*b"name", name),
        (*b"post", post),
    ];
    tables.sort_by_key(|(tag, _)| *tag);

    assemble_sfnt(&tables)
}

#[cfg(feature = "bdf-decode")]
fn assemble_sfnt(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let num_tables = u16::try_from(tables.len()).unwrap_or(0);
    let entry_selector = if num_tables == 0 {
        0u16
    } else {
        u16::try_from(num_tables.ilog2()).unwrap_or(0)
    };
    let search_range = (1u16 << entry_selector).saturating_mul(16);
    let range_shift = num_tables.saturating_mul(16).saturating_sub(search_range);

    let header_len = 12usize + usize::from(num_tables) * 16;
    let total_len: usize = header_len
        + tables
            .iter()
            .map(|(_, data)| (data.len() + 3) & !3)
            .sum::<usize>();

    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&SFNT_VERSION_TRUETYPE.to_be_bytes());
    out.extend_from_slice(&num_tables.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&range_shift.to_be_bytes());

    let mut offset = u32::try_from(header_len).unwrap_or(0);
    let mut head_offset = None;

    for (tag, data) in tables {
        if tag == b"head" {
            head_offset = Some(usize::try_from(offset).unwrap_or(0));
        }
        let checksum = sfnt_table_checksum(data);
        let length = u32::try_from(data.len()).unwrap_or(0);
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum.to_be_bytes());
        out.extend_from_slice(&offset.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
        let padded = (length + 3) & !3;
        offset = offset.wrapping_add(padded);
    }

    for (_, data) in tables {
        out.extend_from_slice(data);
        let pad = (4 - (data.len() % 4)) % 4;
        out.resize(out.len() + pad, 0);
    }

    if let Some(h_off) = head_offset
        && h_off + 12 <= out.len()
    {
        let whole_checksum = sfnt_table_checksum(&out);
        let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(whole_checksum);
        out[h_off + 8..h_off + 12].copy_from_slice(&adjustment.to_be_bytes());
    }

    out
}

#[cfg(feature = "bdf-decode")]
fn build_glyf_and_locations(glyphs: &[MinimalGlyphSpec]) -> (Vec<u8>, Vec<u8>, u16, u16, [i16; 4]) {
    let mut glyf = Vec::new();
    let mut locations = Vec::with_capacity((glyphs.len() + 1) * 4);
    let mut max_points = 0u16;
    let mut max_contours = 0u16;
    let mut bounds_left = i16::MAX;
    let mut bounds_bottom = i16::MAX;
    let mut bounds_right = i16::MIN;
    let mut bounds_top = i16::MIN;
    let mut has_bounds = false;

    for glyph in glyphs {
        let start = u32::try_from(glyf.len()).unwrap_or(0);
        locations.extend_from_slice(&start.to_be_bytes());

        if glyph.rects.is_empty() {
            continue;
        }

        let rect_count = glyph.rects.len().min(usize::from(u16::MAX / 4));
        let rects = &glyph.rects[..rect_count];
        let num_contours = i16::try_from(rects.len()).unwrap_or(i16::MAX);
        let num_points = u16::try_from(rects.len() * 4).unwrap_or(u16::MAX);
        max_contours = max_contours.max(u16::try_from(rects.len()).unwrap_or(u16::MAX));
        max_points = max_points.max(num_points);

        let mut x_min = i16::MAX;
        let mut y_min = i16::MAX;
        let mut x_max = i16::MIN;
        let mut y_max = i16::MIN;
        for r in rects {
            x_min = x_min.min(r.x_min);
            y_min = y_min.min(r.y_min);
            x_max = x_max.max(r.x_max);
            y_max = y_max.max(r.y_max);
        }
        bounds_left = bounds_left.min(x_min);
        bounds_bottom = bounds_bottom.min(y_min);
        bounds_right = bounds_right.max(x_max);
        bounds_top = bounds_top.max(y_max);
        has_bounds = true;

        // Glyph header (10 bytes)
        glyf.extend_from_slice(&num_contours.to_be_bytes());
        glyf.extend_from_slice(&x_min.to_be_bytes());
        glyf.extend_from_slice(&y_min.to_be_bytes());
        glyf.extend_from_slice(&x_max.to_be_bytes());
        glyf.extend_from_slice(&y_max.to_be_bytes());

        // endPtsOfContours
        for i in 0..rects.len() {
            let end_pt = u16::try_from(i * 4 + 3).unwrap_or(u16::MAX);
            glyf.extend_from_slice(&end_pt.to_be_bytes());
        }
        // instructionLength = 0
        glyf.extend_from_slice(&0u16.to_be_bytes());

        // Flags: 0x01 (ON_CURVE_POINT), 16-bit signed deltas for both x and y.
        glyf.resize(glyf.len() + rects.len() * 4, 0x01u8);

        // X coordinates (deltas)
        let mut prev_x = 0i16;
        for r in rects {
            for x in [r.x_min, r.x_min, r.x_max, r.x_max] {
                let dx = x.wrapping_sub(prev_x);
                glyf.extend_from_slice(&dx.to_be_bytes());
                prev_x = x;
            }
        }

        // Y coordinates (deltas)
        let mut prev_y = 0i16;
        for r in rects {
            for y in [r.y_min, r.y_max, r.y_max, r.y_min] {
                let dy = y.wrapping_sub(prev_y);
                glyf.extend_from_slice(&dy.to_be_bytes());
                prev_y = y;
            }
        }

        // Pad glyph record to 4-byte boundary.
        let pad = (4 - (glyf.len() % 4)) % 4;
        glyf.resize(glyf.len() + pad, 0);
    }

    // Ensure `glyf` is non-empty (at least 4 zero bytes) so parsers/compressors never reject an empty `glyf` table.
    if glyf.is_empty() {
        glyf.extend_from_slice(&[0u8; 4]);
    }

    let final_offset = u32::try_from(glyf.len()).unwrap_or(0);
    locations.extend_from_slice(&final_offset.to_be_bytes());

    let bbox = if has_bounds {
        [bounds_left, bounds_bottom, bounds_right, bounds_top]
    } else {
        [0, 0, 0, 0]
    };

    (glyf, locations, max_points, max_contours, bbox)
}

#[cfg(feature = "bdf-decode")]
fn build_head_table(units_per_em: u16, bbox: [i16; 4]) -> Vec<u8> {
    let mut head = Vec::with_capacity(54);
    head.extend_from_slice(&1u16.to_be_bytes()); // majorVersion
    head.extend_from_slice(&0u16.to_be_bytes()); // minorVersion
    head.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // fontRevision 1.0
    head.extend_from_slice(&0u32.to_be_bytes()); // checkSumAdjustment (filled later)
    head.extend_from_slice(&0x5F0F_3CF5_u32.to_be_bytes()); // magicNumber
    head.extend_from_slice(&0x000B_u16.to_be_bytes()); // flags
    head.extend_from_slice(&units_per_em.to_be_bytes());
    head.extend_from_slice(&0i64.to_be_bytes()); // created
    head.extend_from_slice(&0i64.to_be_bytes()); // modified
    head.extend_from_slice(&bbox[0].to_be_bytes()); // xMin
    head.extend_from_slice(&bbox[1].to_be_bytes()); // yMin
    head.extend_from_slice(&bbox[2].to_be_bytes()); // xMax
    head.extend_from_slice(&bbox[3].to_be_bytes()); // yMax
    head.extend_from_slice(&0u16.to_be_bytes()); // macStyle
    head.extend_from_slice(&8u16.to_be_bytes()); // lowestRecPPEM
    head.extend_from_slice(&2i16.to_be_bytes()); // fontDirectionHint
    head.extend_from_slice(&1i16.to_be_bytes()); // indexToLocFormat (1 = 32-bit offsets)
    head.extend_from_slice(&0i16.to_be_bytes()); // glyphDataFormat
    head
}

#[cfg(feature = "bdf-decode")]
fn build_hhea_table(ascender: i16, descender: i16, max_advance: u16, num_glyphs: u16) -> Vec<u8> {
    let mut hhea = Vec::with_capacity(36);
    hhea.extend_from_slice(&1u16.to_be_bytes()); // majorVersion
    hhea.extend_from_slice(&0u16.to_be_bytes()); // minorVersion
    hhea.extend_from_slice(&ascender.to_be_bytes());
    hhea.extend_from_slice(&descender.to_be_bytes());
    hhea.extend_from_slice(&0i16.to_be_bytes()); // lineGap
    hhea.extend_from_slice(&max_advance.to_be_bytes());
    hhea.extend_from_slice(&0i16.to_be_bytes()); // minLeftSideBearing
    hhea.extend_from_slice(&0i16.to_be_bytes()); // minRightSideBearing
    hhea.extend_from_slice(&i16::try_from(max_advance).unwrap_or(i16::MAX).to_be_bytes()); // xMaxExtent
    hhea.extend_from_slice(&1i16.to_be_bytes()); // caretSlopeRise
    hhea.extend_from_slice(&0i16.to_be_bytes()); // caretSlopeRun
    hhea.extend_from_slice(&0i16.to_be_bytes()); // caretOffset
    hhea.extend_from_slice(&[0u8; 8]); // reserved
    hhea.extend_from_slice(&0i16.to_be_bytes()); // metricDataFormat
    hhea.extend_from_slice(&num_glyphs.to_be_bytes()); // numberOfHMetrics
    hhea
}

#[cfg(feature = "bdf-decode")]
fn build_hmtx_table(glyphs: &[MinimalGlyphSpec]) -> Vec<u8> {
    let mut hmtx = Vec::with_capacity(glyphs.len() * 4);
    for g in glyphs {
        hmtx.extend_from_slice(&g.advance_width.to_be_bytes());
        hmtx.extend_from_slice(&g.lsb.to_be_bytes());
    }
    hmtx
}

#[cfg(feature = "bdf-decode")]
fn build_maxp_table(num_glyphs: u16, max_points: u16, max_contours: u16) -> Vec<u8> {
    let mut maxp = Vec::with_capacity(32);
    maxp.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // version 1.0
    maxp.extend_from_slice(&num_glyphs.to_be_bytes());
    maxp.extend_from_slice(&max_points.to_be_bytes());
    maxp.extend_from_slice(&max_contours.to_be_bytes());
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxCompositePoints
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxCompositeContours
    maxp.extend_from_slice(&2u16.to_be_bytes()); // maxZones
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxTwilightPoints
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxStorage
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxFunctionDefs
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxInstructionDefs
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxStackElements
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxSizeOfInstructions
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxComponentElements
    maxp.extend_from_slice(&0u16.to_be_bytes()); // maxComponentDepth
    maxp
}

#[cfg(feature = "bdf-decode")]
fn build_os2_table(spec: &MinimalSfntSpec, glyphs: &[MinimalGlyphSpec]) -> Vec<u8> {
    let mut first_char = 0xFFFFu16;
    let mut last_char = 0u16;
    for g in glyphs {
        if let Some(cp) = g.codepoint {
            first_char = first_char.min(cp);
            last_char = last_char.max(cp);
        }
    }
    if first_char == 0xFFFF {
        first_char = 0;
    }

    let avg_width = if glyphs.is_empty() {
        0i16
    } else {
        let sum: u64 = glyphs.iter().map(|g| u64::from(g.advance_width)).sum();
        i16::try_from(sum / u64::try_from(glyphs.len()).unwrap_or(1)).unwrap_or(i16::MAX)
    };

    let win_ascent = u16::try_from(spec.ascender.max(0)).unwrap_or(0);
    let win_descent = spec.descender.unsigned_abs();

    let mut os2 = Vec::with_capacity(96);
    os2.extend_from_slice(&4u16.to_be_bytes()); // version 4
    os2.extend_from_slice(&avg_width.to_be_bytes()); // xAvgCharWidth
    os2.extend_from_slice(&400u16.to_be_bytes()); // usWeightClass (Regular)
    os2.extend_from_slice(&5u16.to_be_bytes()); // usWidthClass (Medium)
    os2.extend_from_slice(&0u16.to_be_bytes()); // fsType
    os2.extend_from_slice(&[0u8; 22]); // subscript/superscript/strikeout/familyClass
    os2.extend_from_slice(&[0u8; 10]); // panose
    os2.extend_from_slice(&[0u8; 16]); // ulUnicodeRange1..4
    os2.extend_from_slice(b"TRDX"); // achVendID
    os2.extend_from_slice(&0x0040_u16.to_be_bytes()); // fsSelection (REGULAR)
    os2.extend_from_slice(&first_char.to_be_bytes()); // usFirstCharIndex
    os2.extend_from_slice(&last_char.to_be_bytes()); // usLastCharIndex
    os2.extend_from_slice(&spec.ascender.to_be_bytes()); // sTypoAscender
    os2.extend_from_slice(&spec.descender.to_be_bytes()); // sTypoDescender
    os2.extend_from_slice(&0i16.to_be_bytes()); // sTypoLineGap
    os2.extend_from_slice(&win_ascent.to_be_bytes()); // usWinAscent
    os2.extend_from_slice(&win_descent.to_be_bytes()); // usWinDescent
    os2.extend_from_slice(&1u32.to_be_bytes()); // ulCodePageRange1 (Latin 1)
    os2.extend_from_slice(&0u32.to_be_bytes()); // ulCodePageRange2
    os2.extend_from_slice(&(spec.ascender / 2).to_be_bytes()); // sxHeight
    os2.extend_from_slice(&spec.ascender.to_be_bytes()); // sCapHeight
    os2.extend_from_slice(&0u16.to_be_bytes()); // usDefaultChar
    os2.extend_from_slice(&0x0020_u16.to_be_bytes()); // usBreakChar (space)
    os2.extend_from_slice(&0u16.to_be_bytes()); // usMaxContext
    os2
}

#[cfg(feature = "bdf-decode")]
fn build_cmap_format4(glyphs: &[MinimalGlyphSpec]) -> Vec<u8> {
    let mut mappings: Vec<(u16, u16)> = glyphs
        .iter()
        .enumerate()
        .filter_map(|(gid, g)| {
            let cp = g.codepoint?;
            if cp == 0xFFFF {
                return None;
            }
            let gid_u16 = u16::try_from(gid).ok()?;
            Some((cp, gid_u16))
        })
        .collect();
    mappings.sort_by_key(|(cp, _)| *cp);
    mappings.dedup_by_key(|(cp, _)| *cp);

    // One segment per codepoint + terminal 0xFFFF segment.
    let seg_count = u16::try_from(mappings.len() + 1).unwrap_or(1);
    let seg_count_x2 = seg_count.saturating_mul(2);
    let entry_selector = u16::try_from(seg_count.ilog2()).unwrap_or(0);
    let search_range = (1u16 << entry_selector).saturating_mul(2);
    let range_shift = seg_count_x2.saturating_sub(search_range);

    let subtable_len = 16u16.saturating_add(seg_count.saturating_mul(8));
    let mut subtable = Vec::with_capacity(usize::from(subtable_len));
    subtable.extend_from_slice(&4u16.to_be_bytes()); // format 4
    subtable.extend_from_slice(&subtable_len.to_be_bytes());
    subtable.extend_from_slice(&0u16.to_be_bytes()); // language
    subtable.extend_from_slice(&seg_count_x2.to_be_bytes());
    subtable.extend_from_slice(&search_range.to_be_bytes());
    subtable.extend_from_slice(&entry_selector.to_be_bytes());
    subtable.extend_from_slice(&range_shift.to_be_bytes());

    // endCode
    for (cp, _) in &mappings {
        subtable.extend_from_slice(&cp.to_be_bytes());
    }
    subtable.extend_from_slice(&0xFFFFu16.to_be_bytes());

    // reservedPad
    subtable.extend_from_slice(&0u16.to_be_bytes());

    // startCode
    for (cp, _) in &mappings {
        subtable.extend_from_slice(&cp.to_be_bytes());
    }
    subtable.extend_from_slice(&0xFFFFu16.to_be_bytes());

    // idDelta
    for (cp, gid) in &mappings {
        let delta = gid.wrapping_sub(*cp);
        subtable.extend_from_slice(&delta.to_be_bytes());
    }
    subtable.extend_from_slice(&1u16.to_be_bytes());

    // idRangeOffset (all 0)
    for _ in 0..seg_count {
        subtable.extend_from_slice(&0u16.to_be_bytes());
    }

    // cmap header: 1 encoding record (Platform 3 Windows, Encoding 1 Unicode BMP)
    let mut cmap = Vec::with_capacity(12 + subtable.len());
    cmap.extend_from_slice(&0u16.to_be_bytes()); // version
    cmap.extend_from_slice(&1u16.to_be_bytes()); // numTables
    cmap.extend_from_slice(&3u16.to_be_bytes()); // platformID = Windows
    cmap.extend_from_slice(&1u16.to_be_bytes()); // encodingID = Unicode BMP
    cmap.extend_from_slice(&12u32.to_be_bytes()); // subtableOffset
    cmap.extend_from_slice(&subtable);
    cmap
}

#[cfg(feature = "bdf-decode")]
fn build_name_table(family: &str, subfamily: &str) -> Vec<u8> {
    let full_name = if subfamily.is_empty() || subfamily.eq_ignore_ascii_case("regular") {
        family.to_owned()
    } else {
        format!("{family} {subfamily}")
    };
    let ps_name: String = full_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let ps_name = if ps_name.is_empty() {
        "TraduxFont".to_owned()
    } else {
        ps_name
    };

    let entries: [(u16, &str); 4] = [(1, family), (2, subfamily), (4, &full_name), (6, &ps_name)];

    let mut string_storage = Vec::new();
    let mut records = Vec::with_capacity(entries.len());
    for (name_id, text) in entries {
        let offset = u16::try_from(string_storage.len()).unwrap_or(0);
        for unit in text.encode_utf16() {
            string_storage.extend_from_slice(&unit.to_be_bytes());
        }
        let length = u16::try_from(string_storage.len()).unwrap_or(0) - offset;
        records.push((name_id, length, offset));
    }

    let count = u16::try_from(records.len()).unwrap_or(0);
    let storage_offset = 6u16 + count * 12;
    let mut name = Vec::with_capacity(usize::from(storage_offset) + string_storage.len());
    name.extend_from_slice(&0u16.to_be_bytes()); // format 0
    name.extend_from_slice(&count.to_be_bytes());
    name.extend_from_slice(&storage_offset.to_be_bytes());
    for (name_id, length, offset) in records {
        name.extend_from_slice(&3u16.to_be_bytes()); // platformID = Windows
        name.extend_from_slice(&1u16.to_be_bytes()); // encodingID = Unicode BMP
        name.extend_from_slice(&0x0409u16.to_be_bytes()); // languageID = en-US
        name.extend_from_slice(&name_id.to_be_bytes());
        name.extend_from_slice(&length.to_be_bytes());
        name.extend_from_slice(&offset.to_be_bytes());
    }
    name.extend_from_slice(&string_storage);
    name
}

#[cfg(feature = "bdf-decode")]
fn build_post_table() -> Vec<u8> {
    let mut post = Vec::with_capacity(32);
    post.extend_from_slice(&0x0003_0000_u32.to_be_bytes()); // version 3.0 (no glyph names)
    post.extend_from_slice(&0u32.to_be_bytes()); // italicAngle
    post.extend_from_slice(&(-100i16).to_be_bytes()); // underlinePosition
    post.extend_from_slice(&50i16.to_be_bytes()); // underlineThickness
    post.extend_from_slice(&0u32.to_be_bytes()); // isFixedPitch
    post.extend_from_slice(&[0u8; 16]); // memory usage fields
    post
}
