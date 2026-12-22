//! Presentation scopes share the owner's layout, state and focus tree.
use gpui::{IntoElement, NativeOverlay, NativeOverlayInput, Window, native_overlay};

pub fn enable_native_child_overlays(window: &mut Window) -> Result<(), String> {
    window
        .set_native_child_surface_mode(true)
        .map_err(|error| error.to_string())
}

pub fn zzclaw_region_overlay(content: impl IntoElement) -> NativeOverlay {
    native_overlay(content, NativeOverlayInput::Region)
}

pub fn zzclaw_passive_overlay(content: impl IntoElement) -> NativeOverlay {
    native_overlay(content, NativeOverlayInput::Passive)
}

pub fn zzclaw_modal_overlay(content: impl IntoElement) -> NativeOverlay {
    native_overlay(content, NativeOverlayInput::Modal)
}
