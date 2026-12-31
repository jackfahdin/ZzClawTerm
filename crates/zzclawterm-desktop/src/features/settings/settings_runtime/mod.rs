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

    fn use_chinese_project_pages(&self) -> bool {
        matches!(
            crate::i18n::normalize_locale(&self.settings.summary().language).as_ref(),
            "zh-CN" | "zh-TW"
        )
    }

    pub(in crate::features) fn open_project_homepage(&mut self, cx: &mut Context<Self>) {
        let url = if self.use_chinese_project_pages() {
            env!("CARGO_PKG_HOMEPAGE")
        } else {
            "https://jackfahdin.github.io/en/projects/zzclawterm/"
        };
        self.open_external_url_for_ui(url, cx);
    }

    fn open_manual_page(&mut self, chinese: &str, english: &str, cx: &mut Context<Self>) {
        let (directory, page) = if self.use_chinese_project_pages() {
            ("docs", chinese)
        } else {
            ("i18n/en/docusaurus-plugin-content-docs/current", english)
        };
        let url = format!(
            "https://github.com/jackfahdin/ZzClawTerm/blob/master/docs-site/{directory}/{page}"
        );
        self.open_external_url_for_ui(&url, cx);
    }

    pub(in crate::features) fn open_documentation(&mut self, cx: &mut Context<Self>) {
        self.open_manual_page("intro.md", "intro.md", cx);
    }

    pub(in crate::features) fn open_quick_command_import_docs(&mut self, cx: &mut Context<Self>) {
        self.open_manual_page(
            "guide/quick-commands.md#导入快捷命令",
            "guide/quick-commands.md#import-quick-commands",
            cx,
        );
    }
}
