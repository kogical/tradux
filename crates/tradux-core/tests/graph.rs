//! Graph routing, cost ranking, registry lookup, and re-routing tests.

use std::io;
use std::io::Cursor;

use tradux_core::Adapter;
use tradux_core::ConversionGraph;
use tradux_core::Cost;
use tradux_core::DataValue;
use tradux_core::Decoder;
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Metadata;
use tradux_core::PlanStep;
use tradux_core::ReadSeek;
use tradux_core::Registry;
use tradux_core::Result;

fn format_info(
    id: &'static str,
    name: &'static str,
    medium: Medium,
    extensions: &'static [&'static str],
    mime_types: &'static [&'static str],
    lossless: bool,
) -> FormatInfo {
    FormatInfo {
        id: FormatId::new(id),
        name,
        medium,
        extensions,
        mime_types,
        lossless,
    }
}

#[derive(Debug)]
struct StaticDecoder {
    info: FormatInfo,
    cost: Cost,
    should_fail: bool,
}

impl Decoder for StaticDecoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn cost(&self) -> Cost {
        self.cost
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        if self.should_fail {
            return Err(Error::decode(self.info.id.clone(), "simulated failure"));
        }
        let mut buf = String::new();
        src.read_to_string(&mut buf)?;
        Ok(Media::data(DataValue::String(buf)))
    }
}

#[derive(Debug)]
struct StaticEncoder {
    info: FormatInfo,
    cost: Cost,
    prefix: &'static str,
    should_fail: bool,
}

impl Encoder for StaticEncoder {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn base_cost(&self) -> Cost {
        self.cost
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        if self.info.lossless {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(self.cost, vec!["truncated representation"])
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        if self.should_fail {
            return Err(Error::encode(
                self.info.id.clone(),
                "simulated encode failure",
            ));
        }
        match media {
            Media::Data {
                value: DataValue::String(s),
                ..
            } => {
                dst.write_all(self.prefix.as_bytes())?;
                dst.write_all(s.as_bytes())?;
                Ok(())
            }
            Media::Opaque { payload, .. } => {
                dst.write_all(self.prefix.as_bytes())?;
                dst.write_all(payload)?;
                Ok(())
            }
            other => Err(Error::IncompatibleMedium {
                expected: self.info.medium,
                actual: other.medium(),
            }),
        }
    }
}

#[derive(Debug)]
struct DataToCustomAdapter {
    id: &'static str,
    cost: Cost,
}

impl Adapter for DataToCustomAdapter {
    fn id(&self) -> &'static str {
        self.id
    }

    fn source_medium(&self) -> Medium {
        Medium::Data
    }

    fn target_medium(&self) -> Medium {
        Medium::Other("custom-blob")
    }

    fn cost(&self) -> Cost {
        self.cost
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        match media {
            Media::Data {
                value: DataValue::String(s),
                metadata,
            } => Ok(Media::Opaque {
                medium: "custom-blob",
                payload: s.into_bytes(),
                metadata,
            }),
            other => Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: other.medium(),
            }),
        }
    }
}

#[test]
fn registry_lookup_by_id_extension_and_mime() {
    let mut reg = Registry::new();
    let info = format_info(
        "json",
        "JSON",
        Medium::Data,
        &["json"],
        &["application/json"],
        true,
    );
    reg.register_decoder(StaticDecoder {
        info,
        cost: Cost::LOSSLESS,
        should_fail: false,
    });

    assert!(reg.format(&FormatId::new("json")).is_some());
    assert!(reg.format_by_extension("JSON").is_some());
    assert!(reg.format_by_extension(".json").is_some());
    assert!(
        reg.format_by_mime("application/json; charset=utf-8")
            .is_some()
    );
    assert!(reg.format_by_extension("yaml").is_none());
}

#[test]
fn data_value_preserves_order_and_non_string_keys() {
    let value = DataValue::map([
        (DataValue::Int(2), DataValue::String("two".into())),
        (DataValue::Int(1), DataValue::String("one".into())),
        (DataValue::Bool(true), DataValue::Null),
    ]);

    assert_eq!(
        value.get(&DataValue::Int(1)),
        Some(&DataValue::String("one".into()))
    );
    assert_eq!(value.get(&DataValue::Bool(true)), Some(&DataValue::Null));

    if let DataValue::Map(entries) = value {
        assert_eq!(entries[0].0, DataValue::Int(2));
        assert_eq!(entries[1].0, DataValue::Int(1));
    } else {
        panic!("expected DataValue::Map");
    }
}

#[test]
fn graph_prefers_cheaper_lossless_path() -> Result<()> {
    let mut reg = Registry::new();
    let fmt_a = format_info(
        "a",
        "Format A",
        Medium::Data,
        &["a"],
        &["application/x-a"],
        true,
    );
    let fmt_b_lossy = format_info(
        "b",
        "Format B",
        Medium::Data,
        &["b"],
        &["application/x-b"],
        false,
    );
    let fmt_b_lossless = format_info(
        "b",
        "Format B",
        Medium::Data,
        &["b"],
        &["application/x-b"],
        true,
    );

    reg.register_decoder(StaticDecoder {
        info: fmt_a,
        cost: Cost::LOSSLESS,
        should_fail: false,
    });
    reg.register_encoder(StaticEncoder {
        info: fmt_b_lossy,
        cost: Cost::LOSSY,
        prefix: "lossy:",
        should_fail: false,
    });
    reg.register_encoder(StaticEncoder {
        info: fmt_b_lossless,
        cost: Cost::LOSSLESS,
        prefix: "lossless:",
        should_fail: false,
    });

    let graph = ConversionGraph::new(reg);
    let plan = graph.plan(&FormatId::new("a"), &FormatId::new("b"))?;
    assert_eq!(plan.estimated_cost, Cost::new(20));

    let mut src = Cursor::new(b"hello");
    let mut dst = Vec::new();
    let report = graph.convert(&FormatId::new("a"), &FormatId::new("b"), &mut src, &mut dst)?;
    assert_eq!(dst, b"lossless:hello");
    assert_eq!(report.attempts, 1);
    assert!(report.lossiness.iter().all(Lossiness::is_lossless));
    Ok(())
}

#[test]
fn graph_routes_across_media_via_adapter() -> Result<()> {
    let mut reg = Registry::new();
    let fmt_a = format_info("a", "Format A", Medium::Data, &["a"], &[], true);
    let fmt_blob = format_info(
        "blob",
        "Custom Blob",
        Medium::Other("custom-blob"),
        &["blob"],
        &[],
        true,
    );

    reg.register_decoder(StaticDecoder {
        info: fmt_a,
        cost: Cost::LOSSLESS,
        should_fail: false,
    });
    reg.register_adapter(DataToCustomAdapter {
        id: "data-to-blob",
        cost: Cost::CROSS_MEDIUM,
    });
    reg.register_encoder(StaticEncoder {
        info: fmt_blob,
        cost: Cost::LOSSLESS,
        prefix: "blob:",
        should_fail: false,
    });

    let graph = ConversionGraph::new(reg);
    let plan = graph.plan(&FormatId::new("a"), &FormatId::new("blob"))?;
    assert_eq!(
        plan.steps,
        vec![
            PlanStep::Decode {
                format: FormatId::new("a"),
                medium: Medium::Data,
                cost: Cost::LOSSLESS,
            },
            PlanStep::Adapt {
                adapter: "data-to-blob",
                from: Medium::Data,
                to: Medium::Other("custom-blob"),
                cost: Cost::CROSS_MEDIUM,
            },
            PlanStep::Encode {
                medium: Medium::Other("custom-blob"),
                format: FormatId::new("blob"),
                cost: Cost::LOSSLESS,
            },
        ]
    );
    assert_eq!(plan.estimated_cost, Cost::new(10_020));

    let mut src = Cursor::new(b"payload");
    let mut dst = Vec::new();
    let report = graph.convert(
        &FormatId::new("a"),
        &FormatId::new("blob"),
        &mut src,
        &mut dst,
    )?;
    assert_eq!(dst, b"blob:payload");
    assert_eq!(report.attempts, 1);
    Ok(())
}

#[test]
fn graph_reroutes_when_cheapest_step_fails() -> Result<()> {
    let mut reg = Registry::new();
    let fmt_a = format_info("a", "Format A", Medium::Data, &["a"], &[], true);
    let fmt_b = format_info("b", "Format B", Medium::Data, &["b"], &[], true);

    reg.register_decoder(StaticDecoder {
        info: fmt_a.clone(),
        cost: Cost::new(5),
        should_fail: true,
    });
    reg.register_decoder(StaticDecoder {
        info: fmt_a,
        cost: Cost::new(20),
        should_fail: false,
    });
    reg.register_encoder(StaticEncoder {
        info: fmt_b.clone(),
        cost: Cost::new(5),
        prefix: "broken:",
        should_fail: true,
    });
    reg.register_encoder(StaticEncoder {
        info: fmt_b,
        cost: Cost::new(30),
        prefix: "fallback:",
        should_fail: false,
    });

    let graph = ConversionGraph::new(reg);
    let mut src = Cursor::new(b"data");
    let mut dst = Vec::new();
    let report = graph.convert(&FormatId::new("a"), &FormatId::new("b"), &mut src, &mut dst)?;

    assert_eq!(dst, b"fallback:data");
    assert_eq!(report.attempts, 3);
    assert_eq!(report.plan.estimated_cost, Cost::new(50));
    Ok(())
}

#[test]
fn graph_reports_unknown_no_path_and_all_failed() {
    let mut reg = Registry::new();
    let fmt_a = format_info("a", "Format A", Medium::Data, &["a"], &[], true);
    let fmt_b = format_info("b", "Format B", Medium::Image, &["b"], &[], true);

    reg.register_decoder(StaticDecoder {
        info: fmt_a.clone(),
        cost: Cost::LOSSLESS,
        should_fail: true,
    });
    reg.register_encoder(StaticEncoder {
        info: fmt_a,
        cost: Cost::LOSSLESS,
        prefix: "",
        should_fail: false,
    });
    reg.register_encoder(StaticEncoder {
        info: fmt_b,
        cost: Cost::LOSSLESS,
        prefix: "",
        should_fail: false,
    });

    let graph = ConversionGraph::new(reg);

    assert!(matches!(
        graph.plan(&FormatId::new("missing"), &FormatId::new("a")),
        Err(Error::UnknownFormat(_))
    ));
    assert!(matches!(
        graph.plan(&FormatId::new("a"), &FormatId::new("b")),
        Err(Error::NoPath { .. })
    ));

    let mut src = Cursor::new(b"x");
    let mut dst = Vec::new();
    assert!(matches!(
        graph.convert(&FormatId::new("a"), &FormatId::new("a"), &mut src, &mut dst),
        Err(Error::AllPathsFailed { .. })
    ));

    let mut meta = Metadata::new();
    meta.insert("author", "tradux");
    assert_eq!(meta.get_text("author"), Some("tradux"));
    assert_eq!(meta.len(), 1);
}
