//! Pure data passed to the native update progress presenter.
//!
//! The updater helper runs after the main process exits, so it cannot access
//! GPUI or the desktop feature state directly.  Keep this contract small,
//! serializable, and cosmetic: a malformed or missing appearance must never
//! prevent an update from being installed.

use serde::{Deserialize, Serialize};

/// Theme and typography values used by the Windows update progress window.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ProgressAppearance {
    /// Opaque RGB colors written as `0xRRGGBB`.
    pub background: u32,
    pub border: u32,
    pub text: u32,
    pub text_secondary: u32,
    pub fill_secondary: u32,
    pub primary: u32,
    pub success: u32,
    pub error: u32,
    pub font_family: String,
    pub font_size: u32,
    pub small_font_size: u32,
    pub border_radius: u32,
}

impl Default for ProgressAppearance {
    fn default() -> Self {
        Self {
            background: 0xffffff,
            border: 0xe5e7eb,
            text: 0x1f2937,
            text_secondary: 0x6b7280,
            fill_secondary: 0xe5e7eb,
            primary: 0x2563eb,
            success: 0x16a34a,
            error: 0xdc2626,
            font_family: "Segoe UI".to_owned(),
            font_size: 14,
            small_font_size: 12,
            border_radius: 10,
        }
    }
}

impl ProgressAppearance {
    /// Bound cosmetic values before they reach a native drawing API.
    pub fn normalized(mut self) -> Self {
        let defaults = Self::default();
        for (color, fallback) in [
            (&mut self.background, defaults.background),
            (&mut self.border, defaults.border),
            (&mut self.text, defaults.text),
            (&mut self.text_secondary, defaults.text_secondary),
            (&mut self.fill_secondary, defaults.fill_secondary),
            (&mut self.primary, defaults.primary),
            (&mut self.success, defaults.success),
            (&mut self.error, defaults.error),
        ] {
            if *color > 0xffffff {
                *color = fallback;
            }
        }
        self.font_family = self
            .font_family
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .take(63)
            .collect();
        if self.font_family.is_empty() {
            self.font_family = defaults.font_family;
        }
        self.font_size = self.font_size.clamp(10, 24);
        self.small_font_size = self.small_font_size.clamp(9, 20);
        self.border_radius = self.border_radius.clamp(4, 16);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::ProgressAppearance;

    #[test]
    fn partial_appearance_uses_defaults() {
        let appearance: ProgressAppearance =
            serde_json::from_str(r#"{"background":1315860,"fontSize":18}"#).unwrap();
        assert_eq!(appearance.background, 0x141414);
        assert_eq!(appearance.font_size, 18);
        assert_eq!(appearance.primary, ProgressAppearance::default().primary);
    }

    #[test]
    fn appearance_normalization_bounds_native_values() {
        let appearance = ProgressAppearance {
            background: u32::MAX,
            font_family: "\0\n ".to_owned(),
            font_size: u32::MAX,
            small_font_size: 0,
            border_radius: u32::MAX,
            ..Default::default()
        }
        .normalized();
        let defaults = ProgressAppearance::default();
        assert_eq!(appearance.background, defaults.background);
        assert_eq!(appearance.font_family, defaults.font_family);
        assert_eq!(appearance.font_size, 24);
        assert_eq!(appearance.small_font_size, 9);
        assert_eq!(appearance.border_radius, 16);
    }
}
