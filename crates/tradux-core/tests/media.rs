//! Unit tests for universal media representations and medium-specific anonymisation hooks.

use tradux_core::Alignment;
use tradux_core::AlphaMode;
use tradux_core::AnonymizePolicy;
use tradux_core::Archive;
use tradux_core::ArchiveEntry;
use tradux_core::ArchiveEntryKind;
use tradux_core::Audio;
use tradux_core::Block;
use tradux_core::CellValue;
use tradux_core::ChannelConfig;
use tradux_core::ChannelLayout;
use tradux_core::Code;
use tradux_core::ColorSpace;
use tradux_core::DataValue;
use tradux_core::Document;
use tradux_core::FixedDocument;
use tradux_core::FixedImage;
use tradux_core::FixedPage;
use tradux_core::FixedTextRun;
use tradux_core::Font;
use tradux_core::FontFormat;
use tradux_core::Image;
use tradux_core::ImageFrame;
use tradux_core::Inline;
use tradux_core::Material3d;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Mesh;
use tradux_core::Mesh3d;
use tradux_core::MetadataCategory;
use tradux_core::MidiEvent;
use tradux_core::MidiTrack;
use tradux_core::Orientation;
use tradux_core::PixelData;
use tradux_core::SampleType;
use tradux_core::Sheet;
use tradux_core::Spreadsheet;
use tradux_core::SymbolicAudio;
use tradux_core::TimedMidiEvent;

#[test]
fn medium_display_and_media_variants_match() {
    let cases = [
        (Media::data(DataValue::Null), Medium::Data, "data"),
        (
            Media::image(Image::from_rgba8(1, 1, vec![0, 0, 0, 255])),
            Medium::Image,
            "image",
        ),
        (
            Media::audio(Audio::new(48_000, vec![vec![0.0]])),
            Medium::Audio,
            "audio",
        ),
        (
            Media::symbolic_audio(SymbolicAudio::new(480, Vec::new())),
            Medium::SymbolicAudio,
            "symbolic-audio",
        ),
        (
            Media::archive(Archive::new(Vec::new())),
            Medium::Archive,
            "archive",
        ),
        (
            Media::document(Document::new(Vec::new())),
            Medium::Document,
            "document",
        ),
        (
            Media::spreadsheet(Spreadsheet::new(Vec::new())),
            Medium::Spreadsheet,
            "spreadsheet",
        ),
        (
            Media::fixed_document(FixedDocument::new(Vec::new())),
            Medium::FixedLayout,
            "fixed-layout",
        ),
        (Media::font(Font::new(Vec::new())), Medium::Font, "font"),
        (
            Media::mesh3d(Mesh3d::new(Vec::new(), Vec::new())),
            Medium::Mesh3d,
            "mesh3d",
        ),
        (
            Media::code(Code::from_source("wat", "(module)")),
            Medium::Code,
            "code",
        ),
    ];

    for (mut media, expected_medium, expected_display) in cases {
        assert_eq!(media.medium(), expected_medium);
        assert_eq!(expected_medium.to_string(), expected_display);
        assert!(media.metadata().is_empty());
        media
            .metadata_mut()
            .insert_text("author", MetadataCategory::Pii, "Alice");
        assert_eq!(media.metadata().get_text("author"), Some("Alice"));
    }
}

#[test]
fn image_pixel_conversions_and_orientation() {
    assert_eq!(SampleType::U8.bytes_per_sample(), 1);
    assert_eq!(SampleType::U16.bytes_per_sample(), 2);
    assert_eq!(SampleType::F32.bytes_per_sample(), 4);

    assert_eq!(ChannelLayout::Gray.channels(), 1);
    assert!(!ChannelLayout::Gray.has_alpha());
    assert_eq!(ChannelLayout::GrayAlpha.channels(), 2);
    assert!(ChannelLayout::GrayAlpha.has_alpha());
    assert_eq!(ChannelLayout::Rgb.channels(), 3);
    assert!(!ChannelLayout::Rgb.has_alpha());
    assert_eq!(ChannelLayout::Rgba.channels(), 4);
    assert!(ChannelLayout::Rgba.has_alpha());

    for exif in 1..=8 {
        let orient = Orientation::from_exif(exif);
        assert!(orient.is_some());
        assert_eq!(orient.map(Orientation::to_exif), Some(exif));
    }
    assert_eq!(Orientation::from_exif(0), None);
    assert_eq!(Orientation::from_exif(9), None);

    // RGB8 -> RGBA8 and RGBA32F
    let rgb = Image::from_rgb8(1, 1, vec![255, 0, 128]);
    assert!(!rgb.is_animated());
    assert_eq!(rgb.to_rgba8(), Some(vec![255, 0, 128, 255]));
    let f32_px = rgb.to_rgba32f().unwrap_or_default();
    assert_eq!(f32_px.len(), 4);
    assert!((f32_px[0] - 1.0).abs() < 1e-6);
    assert!((f32_px[1] - 0.0).abs() < 1e-6);
    assert!((f32_px[3] - 1.0).abs() < 1e-6);

    // Gray16 -> RGBA8 and RGBA32F
    let gray16 = Image::from_frame(
        ImageFrame::new(1, 1, PixelData::U16(vec![u16::MAX])),
        ChannelLayout::Gray,
    );
    assert_eq!(gray16.sample_type, SampleType::U16);
    assert_eq!(gray16.to_rgba8(), Some(vec![255, 255, 255, 255]));
    assert_eq!(gray16.to_rgba32f(), Some(vec![1.0, 1.0, 1.0, 1.0]));

    // HDR F32 RGBA clamps to 0..=255 for to_rgba8
    let hdr = Image::from_rgba32f(1, 1, vec![2.0, -0.5, 0.5, 1.0]);
    assert_eq!(hdr.color_space, ColorSpace::LinearSrgb);
    assert_eq!(hdr.to_rgba8(), Some(vec![255, 0, 128, 255]));
    assert_eq!(hdr.to_rgba32f(), Some(vec![2.0, -0.5, 0.5, 1.0]));

    // Animated image
    let mut anim = Image::from_rgba8(2, 2, vec![0; 16]);
    let mut frame2 = ImageFrame::new(2, 2, PixelData::U8(vec![255; 16]));
    frame2.delay_ms = 100;
    frame2.x_offset = 1;
    frame2.y_offset = 2;
    anim.frames.push(frame2);
    anim.loop_count = Some(0);
    anim.alpha_mode = AlphaMode::Premultiplied;
    assert!(anim.is_animated());
}

#[test]
fn image_anonymize_respects_sizing_all_and_all_strict() {
    let make_image_media = || {
        let mut img = Image::from_rgba8(2, 2, vec![0; 16]);
        img.dpi = Some((300.0, 300.0));
        img.thumbnail = Some(Box::new(Image::from_rgba8(1, 1, vec![0; 4])));
        img.color_space = ColorSpace::Icc(vec![1, 2, 3, 4]);
        img.orientation = Orientation::Rotate90;
        let mut media = Media::image(img);
        media
            .metadata_mut()
            .insert_text("exif.author", MetadataCategory::Pii, "Alice");
        media
    };

    // Sizing strips dpi + thumbnail, keeps author, ICC, orientation.
    let mut m_sizing = make_image_media();
    assert_eq!(m_sizing.anonymize(&AnonymizePolicy::sizing()), 2);
    if let Media::Image { image, metadata } = m_sizing {
        assert!(image.dpi.is_none());
        assert!(image.thumbnail.is_none());
        assert_eq!(image.color_space, ColorSpace::Icc(vec![1, 2, 3, 4]));
        assert_eq!(image.orientation, Orientation::Rotate90);
        assert_eq!(metadata.get_text("exif.author"), Some("Alice"));
    }

    // All strips author + dpi + thumbnail, keeps rendering-critical ICC + orientation.
    let mut m_all = make_image_media();
    assert_eq!(m_all.anonymize(&AnonymizePolicy::all()), 3);
    if let Media::Image { image, metadata } = m_all {
        assert!(image.dpi.is_none());
        assert!(image.thumbnail.is_none());
        assert_eq!(image.color_space, ColorSpace::Icc(vec![1, 2, 3, 4]));
        assert_eq!(image.orientation, Orientation::Rotate90);
        assert!(metadata.is_empty());
    }

    // AllStrict strips everything including ICC + orientation unless kept by key.
    let mut m_strict = make_image_media();
    let policy = AnonymizePolicy::all_strict().keep_key("image.color_profile");
    assert_eq!(m_strict.anonymize(&policy), 4);
    if let Media::Image { image, .. } = m_strict {
        assert_eq!(image.color_space, ColorSpace::Icc(vec![1, 2, 3, 4]));
        assert_eq!(image.orientation, Orientation::Normal);
    }
}

#[test]
fn audio_interleaved_roundtrips_and_symbolic_midi() {
    let interleaved_f32 = [0.25_f32, -0.25, 0.5, -0.5, 1.0, -1.0];
    let audio = Audio::from_interleaved_f32(48_000, 2, &interleaved_f32);
    assert_eq!(audio.channel_config, ChannelConfig::Stereo);
    assert_eq!(audio.channel_count(), 2);
    assert_eq!(audio.frame_count(), 3);
    assert!((audio.duration_secs() - 3.0 / 48_000.0).abs() < 1e-12);
    assert_eq!(audio.to_interleaved_f32(), interleaved_f32);

    let pcm_i16 = [0_i16, 16384, -16384, 32767];
    let from_i16 = Audio::from_interleaved_i16(44_100, 2, &pcm_i16);
    let back_i16 = from_i16.to_interleaved_i16();
    assert_eq!(back_i16.len(), 4);
    for (&orig, &conv) in pcm_i16.iter().zip(&back_i16) {
        assert!((i32::from(orig) - i32::from(conv)).abs() <= 1);
    }

    let mut track = MidiTrack::new();
    track.name = Some("Lead".to_owned());
    track.events.push(TimedMidiEvent::new(
        0,
        MidiEvent::Tempo {
            microseconds_per_beat: 500_000,
        },
    ));
    track.events.push(TimedMidiEvent::new(
        0,
        MidiEvent::TimeSignature {
            numerator: 4,
            denominator_power: 2,
            clocks_per_click: 24,
            thirty_seconds_per_quarter: 8,
        },
    ));
    track.events.push(TimedMidiEvent::new(
        0,
        MidiEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
        },
    ));
    track.events.push(TimedMidiEvent::new(
        480,
        MidiEvent::NoteOff {
            channel: 0,
            key: 60,
            velocity: 64,
        },
    ));
    track
        .events
        .push(TimedMidiEvent::new(0, MidiEvent::EndOfTrack));

    let midi = SymbolicAudio::new(480, vec![track]);
    assert_eq!(midi.ticks_per_beat, 480);
    assert_eq!(midi.tracks.len(), 1);
    assert_eq!(midi.tracks[0].events.len(), 5);
}

#[test]
fn archive_entries_and_pii_anonymize() {
    let mut file = ArchiveEntry::file("dir/hello.txt", b"hello".to_vec());
    file.mode = Some(0o644);
    file.mtime = Some(1_700_000_000);
    file.uid = Some(1000);
    file.gid = Some(1000);
    file.uname = Some("alice".to_owned());
    file.gname = Some("staff".to_owned());

    let dir = ArchiveEntry::directory("dir");
    let link = ArchiveEntry::symlink("latest", "dir/hello.txt");
    assert_eq!(dir.kind, ArchiveEntryKind::Directory);
    assert_eq!(link.kind, ArchiveEntryKind::Symlink);
    assert_eq!(link.link_target.as_deref(), Some("dir/hello.txt"));

    let mut media = Media::archive(Archive::new(vec![dir, file, link]));
    // Sizing policy leaves archive PII untouched.
    assert_eq!(media.anonymize(&AnonymizePolicy::sizing()), 0);

    // PII policy with keep_key("archive.mtime") strips uid, gid, uname, gname (4 fields) but keeps mtime.
    let policy = AnonymizePolicy::pii().keep_key("archive.mtime");
    assert_eq!(media.anonymize(&policy), 4);
    if let Media::Archive { archive, .. } = media {
        assert_eq!(archive.len(), 3);
        let f = &archive.entries[1];
        assert_eq!(f.mode, Some(0o644));
        assert_eq!(f.mtime, Some(1_700_000_000));
        assert!(f.uid.is_none());
        assert!(f.gid.is_none());
        assert!(f.uname.is_none());
        assert!(f.gname.is_none());
    }
}

#[test]
fn document_spreadsheet_and_fixed_document() {
    let doc = Document::new(vec![
        Block::Heading {
            level: 1,
            content: vec![Inline::Text("Title".to_owned())],
        },
        Block::Paragraph(vec![
            Inline::Strong(vec![Inline::Text("Bold".to_owned())]),
            Inline::SoftBreak,
            Inline::Code("x".to_owned()),
        ]),
        Block::Table {
            headers: vec![vec![Inline::Text("Col".to_owned())]],
            alignments: vec![Alignment::Left],
            rows: vec![vec![vec![Inline::Text("Val".to_owned())]]],
        },
        Block::ThematicBreak,
    ]);
    assert_eq!(doc.blocks.len(), 4);

    let sheet = Sheet::new(
        "Sheet1",
        vec![vec![
            CellValue::String("Total".to_owned()),
            CellValue::Int(42),
            CellValue::Float(3.5),
            CellValue::Bool(true),
            CellValue::Empty,
            CellValue::Formula {
                expression: "=SUM(B1:B1)".to_owned(),
                cached: Some(Box::new(CellValue::Int(42))),
            },
        ]],
    );
    let wb = Spreadsheet::new(vec![sheet]);
    assert_eq!(wb.sheets.len(), 1);
    assert_eq!(wb.sheets[0].rows[0].len(), 6);

    let mut embedded_img = Image::from_rgba8(1, 1, vec![0; 4]);
    embedded_img.dpi = Some((150.0, 150.0));
    let mut page = FixedPage::new(595.28, 841.89);
    page.text = "Hello PDF".to_owned();
    let mut run = FixedTextRun::new("Hello PDF", 72.0, 720.0, 12.0);
    run.font_name = Some("Helvetica".to_owned());
    page.runs.push(run);
    page.images
        .push(FixedImage::new(72.0, 600.0, 100.0, 100.0, embedded_img));
    let mut fixed = FixedDocument::new(vec![page]);
    fixed.raw_pdf = Some(b"%PDF-1.7".to_vec());

    let mut media = Media::fixed_document(fixed);
    // AnonymizePolicy::all strips raw_pdf (Opaque) and embedded image DPI (Sizing).
    assert_eq!(media.anonymize(&AnonymizePolicy::all()), 2);
    if let Media::FixedDocument { document, .. } = media {
        assert!(document.raw_pdf.is_none());
        assert!(document.pages[0].images[0].image.dpi.is_none());
    }
}

#[test]
fn font_mesh3d_and_code_representations() {
    let mut font = Font::new(vec![0, 1, 0, 0]);
    font.family = Some("Inter".to_owned());
    font.subfamily = Some("Regular".to_owned());
    font.units_per_em = Some(2048);
    font.glyph_count = Some(512);
    font.format_hint = Some(FontFormat::TrueType);
    assert_eq!(font.family.as_deref(), Some("Inter"));

    let mut mesh = Mesh::new(
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        vec![0, 1, 2],
    );
    mesh.name = Some("Triangle".to_owned());
    mesh.material_index = Some(0);
    let scene = Mesh3d::new(vec![mesh], vec![Material3d::default()]);
    assert_eq!(scene.meshes.len(), 1);
    assert_eq!(scene.materials.len(), 1);
    assert!((scene.materials[0].roughness - 1.0).abs() < f32::EPSILON);

    let wat = Code::from_source("wat", "(module)");
    assert_eq!(wat.language, "wat");
    assert_eq!(wat.source, "(module)");
    assert!(wat.binary.is_none());

    let wasm = Code::from_binary("wasm", vec![0x00, 0x61, 0x73, 0x6D]);
    assert_eq!(wasm.language, "wasm");
    assert_eq!(wasm.source, "");
    assert_eq!(wasm.binary.as_deref(), Some(&[0x00, 0x61, 0x73, 0x6D][..]));
}
