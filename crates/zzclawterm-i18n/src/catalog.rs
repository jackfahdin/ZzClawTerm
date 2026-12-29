//! The single compiled catalog, its consumer bridge and startup initialization.

use std::borrow::Cow;

// One registry controls picker order and source fixtures.
macro_rules! catalogs {
    ($($locale:literal),+ $(,)?) => {
        pub(crate) const CANONICAL_LOCALES: &[&str] = &[$($locale),+];

        #[cfg(test)]
        pub(crate) const CATALOGS: &[(&str, &str)] = &[
            $(($locale, include_str!(concat!("../locales/", $locale, ".json")))),+
        ];
    };
}

catalogs!("en", "zh-CN", "zh-TW", "ja", "ko", "fr", "pt-BR", "ru");

pub(crate) fn backend() -> rust_i18n::SimpleBackend {
    type Messages = &'static [(&'static str, &'static str)];
    static TABLE: &[(&str, Messages)] = include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));
    TABLE
        .iter()
        .map(|&(locale, messages)| {
            let translations = messages
                .iter()
                .map(|&(key, value)| (Cow::Borrowed(key), Cow::Borrowed(value)))
                .collect();
            (Cow::Borrowed(locale), translations)
        })
        .collect()
}

const I18N_PRELOAD_STACK_BYTES: usize = 16 * 1024 * 1024;
static I18N_PRELOAD_RESULT: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();

/// Build the shared backend once before first render, off the platform UI stack.
pub fn preload() -> Result<(), String> {
    I18N_PRELOAD_RESULT
        .get_or_init(|| {
            std::thread::Builder::new()
                .name("zzclawterm-i18n-preload".to_string())
                .stack_size(I18N_PRELOAD_STACK_BYTES)
                .spawn(|| {
                    let _ = crate::_rust_i18n_backend();
                })
                .map_err(|error| format!("failed to spawn i18n preload worker: {error}"))?
                .join()
                .map_err(|_| "i18n preload worker panicked".to_string())
        })
        .clone()
}

/// A lightweight adapter for rust-i18n's public `backend` option.
/// It borrows the single generated catalog; consumers compile no copy of it.
#[derive(Clone, Copy, Default)]
pub struct SharedCatalogBackend;
impl rust_i18n::Backend for SharedCatalogBackend {
    fn available_locales(&self) -> Vec<std::borrow::Cow<'_, str>> {
        crate::_rust_i18n_backend().available_locales()
    }
    fn translate(&self, locale: &str, key: &str) -> Option<std::borrow::Cow<'_, str>> {
        crate::_rust_i18n_backend().translate(locale, key)
    }
    fn messages_for_locale(
        &self,
        locale: &str,
    ) -> Option<Vec<(std::borrow::Cow<'_, str>, std::borrow::Cow<'_, str>)>> {
        crate::_rust_i18n_backend().messages_for_locale(locale)
    }
}
