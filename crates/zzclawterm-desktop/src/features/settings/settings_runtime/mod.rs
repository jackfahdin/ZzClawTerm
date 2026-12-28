use crate::features::shell::status::shell_status;
use gpui::Context;

use crate::features::ZzClawTermApp;

mod action_layouts;
mod helpers;

pub(super) mod draft;
mod general_interaction;
mod quake_mode;
mod quit;
mod recording_transfer;
mod search_engines;
mod tab;
mod terminal_remote;

pub(in crate::features) use general_interaction::SettingsSaveKind;

impl ZzClawTermApp {
    pub(in crate::features) fn open_external_url_for_ui(
        &mut self,
        url: &str,
        cx: &mut Context<Self>,
    ) {
        let url = url.trim();
        match url::Url::parse(url) {
            Ok(parsed) if matches!(parsed.scheme(), "http" | "https" | "mailto") => {
                cx.open_url(parsed.as_str());
                self.shell.set_operation(shell_status!(
                    "runtimeStatus.openedUrl",
                    Ready,
                    url = url
                ));
            }
            _ => self.shell.set_operation(shell_status!(
                "runtimeStatus.failedToOpenUrlUnsupportedOrInvalidUrl",
                Attention
            )),
        }
        cx.notify();
    }

    pub(in crate::features) fn open_documentation(&mut self, cx: &mut Context<Self>) {
        const DOCS_URL: &str = "https://zzclawterm.app/docs/";
        self.open_external_url_for_ui(DOCS_URL, cx);
    }
}
