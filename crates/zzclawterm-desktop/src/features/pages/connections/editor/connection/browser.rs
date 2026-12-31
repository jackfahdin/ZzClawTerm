//! Editor surface for a browser connection.
//!
//! A browser connection is an address plus the account that signs in to it;
//! there is no transport, no port and no protocol tuning. The section therefore
//! holds one required URL field and the one policy choice that matters — where
//! the page opens — and reuses the shared account/password block so a saved
//! credential can be copied from the connection later.

use crate::models::{ConnectionEditorField, ConnectionEditorSection, ConnectionEditorSelect};
use rust_i18n::t;

use gpui::{
    Context, div,
    prelude::{InteractiveElement, ParentElement, Styled},
};

use crate::features::{ZzClawTermApp, connections::ConnectionEditorToggle};

use super::super::super::list::{
    ConnectionEditorRenderContext, connection_editor_select, editor_field, required,
};
use super::{ConnectionEditorSectionContext, authentication, layout::editor_flag_row};
use zzclawterm_connections_gpui::forms::{EditorCalloutTone, editor_callout, editor_section_group};

pub(super) fn connection_editor_browser_section(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let content = match section.editor.section {
        ConnectionEditorSection::Basic => browser_basic(section, cx),
        ConnectionEditorSection::Network => browser_network(section, cx),
        _ => div(),
    };
    div()
        .debug_selector(|| "connection-editor-browser-section".to_string())
        .flex()
        .flex_col()
        .gap_4()
        .child(content)
}

fn browser_basic(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette, editor, ..
    } = section;
    // An explicit embedded request fails on unsupported platforms. The editor
    // explains that constraint before the user tries to open the connection.
    let embedded_unavailable =
        zzclawterm_core::browser::BrowserOpenMode::from_stored(&editor.browser_open_mode)
            == zzclawterm_core::browser::BrowserOpenMode::Embedded
            && !zzclawterm_core::browser::embedded_supported_here(
                crate::features::browser::embedded_host_ready(),
            );
    // WKWebView can route a page through a proxy from macOS 14 on (per-data
    // store `proxyConfigurations`); older macOS releases and Wayland cannot.
    // On either of those a connection that picked a proxy will be opened in
    // the system browser, so the editor says so before the user wonders why
    // their tunnel was ignored.
    let proxy_embedded_unavailable = !zzclawterm_core::browser::platform_supports_embedded_proxy(
        zzclawterm_core::browser::host_platform(),
        zzclawterm_browser::macos_major_version(),
    ) && (editor
        .proxy_id
        .as_deref()
        .is_some_and(|id| !id.trim().is_empty())
        || editor
            .proxy_jump_id
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty()))
        && !embedded_unavailable;

    let mut body = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(editor_field(
            palette,
            required(t!("dialog.browserAddress")),
            ConnectionEditorField::BrowserUrl,
            section.fields,
            cx,
        ))
        .child(connection_editor_select(
            ConnectionEditorRenderContext {
                palette,
                fields: section.fields,
                cx,
            },
            "connection-editor-browser-open-mode",
            t!("dialog.browserOpenMode"),
            ConnectionEditorSelect::BrowserOpenMode,
        ));
    if embedded_unavailable {
        body = body.child(
            editor_callout(
                palette,
                EditorCalloutTone::Warning,
                t!("dialog.browserEmbeddedUnavailable"),
            )
            .debug_selector(|| "connection-editor-browser-embedded-unavailable".to_owned()),
        );
    } else if proxy_embedded_unavailable {
        body = body.child(
            editor_callout(
                palette,
                EditorCalloutTone::Warning,
                t!("dialog.browserProxyEmbeddedUnavailable"),
            )
            .debug_selector(|| "connection-editor-browser-proxy-embedded-unavailable".to_owned()),
        );
    }
    body = body.child(editor_section_group(
        palette,
        None,
        None,
        None,
        editor_flag_row(
            palette,
            "connection-editor-browser-allow-invalid-certificates",
            t!("dialog.browserAllowInvalidCertificates"),
            None,
            editor.browser_allow_invalid_certificates,
            ConnectionEditorToggle::BrowserAllowInvalidCertificates,
            cx,
        ),
    ));
    // One account picker, at the top: the saved credential is what the page will
    // be signed in with, so it belongs with the identity rather than after the
    // authentication mode. `login_identity` keeps its own picker for the forms
    // whose identity and secret really are separate — drawing both here is what
    // produced two "账户" dropdowns in one form.
    if section.editor.auth_mode == "password" {
        body = body.child(authentication::saved_password_account(section, cx));
    }
    body.child(authentication::login_identity_without_account(section, cx))
        .child(authentication::password_authentication_after_account(
            section, cx,
        ))
}

/// The network page holds the routing decisions a browser connection shares
/// with every other connection. Both a shared proxy entry and an SSH jump host
/// are usable now that each tab runs its own loopback relay; on platforms where
/// the embedded webview has no per-webview proxy API, the Basic page warns that
/// these settings will open the system browser instead.
fn browser_network(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    editor_section_group(
        section.palette,
        Some(t!("panel.network").into()),
        None,
        None,
        section.routing_fields(
            "connection-editor-browser-proxy",
            "connection-editor-browser-proxy-jump",
            cx,
        ),
    )
}
