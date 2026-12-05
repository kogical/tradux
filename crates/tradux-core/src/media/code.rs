//! Universal source and compiled code representation (for example WAT/WASM).

/// Universal representation for textual source code and/or compiled binary code.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Code {
    /// Canonical language identifier (for example `"wat"`, `"wasm"`, `"rust"`).
    pub language: String,
    /// Textual source code (may be empty if only `binary` is populated).
    pub source: String,
    /// Optional compiled binary representation (for example WebAssembly module bytes).
    pub binary: Option<Vec<u8>>,
}

impl Code {
    /// Construct a [`Code`] value from textual source.
    #[must_use]
    pub fn from_source(language: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            language: language.into(),
            source: source.into(),
            binary: None,
        }
    }

    /// Construct a [`Code`] value from compiled binary bytes.
    #[must_use]
    pub fn from_binary(language: impl Into<String>, binary: impl Into<Vec<u8>>) -> Self {
        Self {
            language: language.into(),
            source: String::new(),
            binary: Some(binary.into()),
        }
    }
}
