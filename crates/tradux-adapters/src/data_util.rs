//! Shared formatting helpers for [`DataValue`] adapters.

use std::fmt::Write as _;

use tradux_core::DataValue;

/// Encode raw bytes as lowercase hexadecimal.
pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Convert a [`DataValue`] key into a human-readable column or section name.
pub(crate) fn key_to_string(key: &DataValue) -> String {
    match key {
        DataValue::Null => "null".to_owned(),
        DataValue::Bool(b) => b.to_string(),
        DataValue::Int(i) => i.to_string(),
        DataValue::Float(f) => format_float(*f),
        DataValue::String(s) => s.clone(),
        DataValue::Bytes(b) => hex_encode(b),
        DataValue::Array(_) | DataValue::Map(_) => format_compact(key),
        _ => String::new(),
    }
}

/// Format a floating-point value cleanly without spurious trailing noise.
pub(crate) fn format_float(v: f64) -> String {
    if v.is_nan() {
        "NaN".to_owned()
    } else if v.is_infinite() {
        if v.is_sign_positive() {
            "Infinity".to_owned()
        } else {
            "-Infinity".to_owned()
        }
    } else {
        v.to_string()
    }
}

/// Render a [`DataValue`] as a compact single-line JSON-like string.
pub(crate) fn format_compact(value: &DataValue) -> String {
    let mut out = String::new();
    write_compact(value, &mut out);
    out
}

fn write_compact(value: &DataValue, out: &mut String) {
    match value {
        DataValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        DataValue::Int(i) => {
            let _ = write!(out, "{i}");
        }
        DataValue::Float(f) => out.push_str(&format_float(*f)),
        DataValue::String(s) => write_quoted_str(s, out),
        DataValue::Bytes(b) => {
            out.push('"');
            out.push_str(&hex_encode(b));
            out.push('"');
        }
        DataValue::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_compact(item, out);
            }
            out.push(']');
        }
        DataValue::Map(entries) => {
            out.push('{');
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_quoted_str(&key_to_string(k), out);
                out.push_str(": ");
                write_compact(v, out);
            }
            out.push('}');
        }
        _ => out.push_str("null"),
    }
}

/// Render a [`DataValue`] as pretty-printed multi-line JSON-like text.
#[cfg(feature = "data-document")]
pub(crate) fn format_pretty(value: &DataValue) -> String {
    let mut out = String::new();
    write_pretty(value, 0, &mut out);
    out
}

#[cfg(feature = "data-document")]
fn write_pretty(value: &DataValue, indent: usize, out: &mut String) {
    match value {
        DataValue::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            let child_indent = indent + 2;
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                push_indent(child_indent, out);
                write_pretty(item, child_indent, out);
            }
            out.push('\n');
            push_indent(indent, out);
            out.push(']');
        }
        DataValue::Map(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            let child_indent = indent + 2;
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                push_indent(child_indent, out);
                write_quoted_str(&key_to_string(k), out);
                out.push_str(": ");
                write_pretty(v, child_indent, out);
            }
            out.push('\n');
            push_indent(indent, out);
            out.push('}');
        }
        _ => write_compact(value, out),
    }
}

#[cfg(feature = "data-document")]
fn push_indent(spaces: usize, out: &mut String) {
    for _ in 0..spaces {
        out.push(' ');
    }
}

fn write_quoted_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Collect the union of map keys across an array of [`DataValue::Map`] items,
/// preserving first-seen insertion order.
pub(crate) fn collect_union_keys(rows: &[DataValue]) -> Vec<DataValue> {
    let mut keys: Vec<DataValue> = Vec::new();
    for row in rows {
        if let DataValue::Map(entries) = row {
            for (k, _) in entries {
                if !keys.contains(k) {
                    keys.push(k.clone());
                }
            }
        }
    }
    keys
}
