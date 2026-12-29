//! Shared ZzClawTerm catalogs. No UI or application state is owned here.

rust_i18n::i18n!("i18n-bridge", fallback = "en", backend = catalog::backend());

mod catalog;
mod locale;

// Preserve the public facade used by the desktop and presentation crates.
pub use catalog::{SharedCatalogBackend, preload};
pub use locale::{
    apply_locale, available_locales, detect_system_locale, locale_display_name, normalize_locale,
};

#[cfg(test)]
mod tests;
