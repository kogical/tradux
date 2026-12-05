//! Cross-medium [`tradux_core::Adapter`] implementations for Tradux.
//!
//! Each adapter bridges two distinct universal [`tradux_core::Medium`] types
//! (for example `Data <-> Spreadsheet`, `Audio -> Image`, or `Font -> Image`)
//! so [`tradux_core::ConversionGraph`] can plan and execute multi-hop
//! cross-medium conversions.
//!
//! All adapters are pure Rust, `wasm32-unknown-unknown`-compatible, and gated
//! behind individual Cargo features:
//!
//! - `data-spreadsheet`: [`DataToSpreadsheetAdapter`] and
//!   [`SpreadsheetToDataAdapter`]
//! - `data-document`: [`DataToDocumentAdapter`]
//! - `spreadsheet-document`: [`SpreadsheetToDocumentAdapter`]
//! - `archive-data`: [`ArchiveToDataAdapter`]
//! - `audio-image`: [`AudioToImageAdapter`]
//! - `font-image`: [`FontToImageAdapter`]
//! - `image-document`: [`ImageToDocumentAdapter`]
//! - `code-document`: [`CodeToDocumentAdapter`]
//! - `all`: enables every adapter in this crate

#[cfg(feature = "archive-data")]
pub mod archive_data;
#[cfg(feature = "audio-image")]
pub mod audio_image;
#[cfg(feature = "code-document")]
pub mod code_document;
#[cfg(feature = "data-document")]
pub mod data_document;
#[cfg(feature = "data-spreadsheet")]
pub mod data_spreadsheet;
#[cfg(feature = "font-image")]
pub mod font_image;
#[cfg(feature = "image-document")]
pub mod image_document;
#[cfg(feature = "spreadsheet-document")]
pub mod spreadsheet_document;

#[cfg(any(feature = "data-spreadsheet", feature = "data-document"))]
mod data_util;

#[cfg(feature = "archive-data")]
pub use archive_data::ArchiveToDataAdapter;
#[cfg(feature = "audio-image")]
pub use audio_image::AudioToImageAdapter;
#[cfg(feature = "code-document")]
pub use code_document::CodeToDocumentAdapter;
#[cfg(feature = "data-document")]
pub use data_document::DataToDocumentAdapter;
#[cfg(feature = "data-spreadsheet")]
pub use data_spreadsheet::DataToSpreadsheetAdapter;
#[cfg(feature = "data-spreadsheet")]
pub use data_spreadsheet::SpreadsheetToDataAdapter;
#[cfg(feature = "font-image")]
pub use font_image::FontToImageAdapter;
#[cfg(feature = "image-document")]
pub use image_document::ImageToDocumentAdapter;
#[cfg(feature = "spreadsheet-document")]
pub use spreadsheet_document::SpreadsheetToDocumentAdapter;

/// Register all compiled-in cross-medium adapters into `registry`.
pub fn register_all(registry: &mut tradux_core::Registry) {
    let _ = registry;

    #[cfg(feature = "data-spreadsheet")]
    {
        registry.register_adapter(DataToSpreadsheetAdapter::new());
        registry.register_adapter(SpreadsheetToDataAdapter::new());
    }

    #[cfg(feature = "data-document")]
    {
        registry.register_adapter(DataToDocumentAdapter::new());
    }

    #[cfg(feature = "spreadsheet-document")]
    {
        registry.register_adapter(SpreadsheetToDocumentAdapter::new());
    }

    #[cfg(feature = "archive-data")]
    {
        registry.register_adapter(ArchiveToDataAdapter::new());
    }

    #[cfg(feature = "audio-image")]
    {
        registry.register_adapter(AudioToImageAdapter::new());
    }

    #[cfg(feature = "font-image")]
    {
        registry.register_adapter(FontToImageAdapter::new());
    }

    #[cfg(feature = "image-document")]
    {
        registry.register_adapter(ImageToDocumentAdapter::new());
    }

    #[cfg(feature = "code-document")]
    {
        registry.register_adapter(CodeToDocumentAdapter::new());
    }
}
