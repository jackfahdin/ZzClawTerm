//! One manual request per live document. Only its host owns execution.
use std::time::Duration;

use gpui::Context;
use rust_i18n::t;
use zzclawterm_browser::{
    BrowserCommand,
    protocol::{LoginFillOutcome, Origin},
};

use super::BrowserTab;
use crate::features::ZzClawTermApp;

const TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(super) struct LoginFill {
    pub(super) supported: bool,
    sequence: u64,
    pending: Option<Request>,
    pub(super) outcome: Option<LoginFillOutcome>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Request {
    instance: uuid::Uuid,
    generation: u64,
    navigation: u64,
    token: u64,
}

impl LoginFill {
    /// Keep the sequence across navigation and helper restarts so a late
    /// callback can never complete the next document's request.
    pub(super) fn clear(&mut self) {
        self.pending = None;
        self.outcome = None;
    }

    pub(super) fn disconnect(&mut self) {
        self.clear();
        self.supported = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FillGate {
    Ready,
    NoPage,
    PageFailed,
    Unsupported,
    NoCredentials,
    Busy,
    ForeignOrigin,
}

impl BrowserTab {
    pub(super) fn fill_gate(&self) -> FillGate {
        self.check_fill(self.helper.is_some())
    }

    fn check_fill(&self, live: bool) -> FillGate {
        if self.error.is_some() || self.certificate.is_some() {
            return FillGate::PageFailed;
        }
        if !live
            || self.evicted
            || !self.visible
            || !self.initialized
            || self.loading
            || self.navigation == 0
        {
            return FillGate::NoPage;
        }
        if !self.login_fill.supported {
            return FillGate::Unsupported;
        }
        if self.credentials_pending
            || !self.credentials_sent
            || self
                .credentials
                .as_ref()
                .is_none_or(|c| c.password.is_empty())
        {
            return FillGate::NoCredentials;
        }
        if !Origin::parse(&self.origin_url).is_some_and(|origin| origin.allows(&self.url)) {
            return FillGate::ForeignOrigin;
        }
        if self.login_fill.pending.is_some() {
            return FillGate::Busy;
        }
        FillGate::Ready
    }

    fn request(&self, token: u64) -> Request {
        Request {
            instance: self.instance,
            generation: self.generation,
            navigation: self.navigation,
            token,
        }
    }

    fn begin_fill(&mut self) -> Request {
        self.login_fill.sequence = self.login_fill.sequence.wrapping_add(1);
        let request = self.request(self.login_fill.sequence);
        self.login_fill.pending = Some(request);
        self.login_fill.outcome = None;
        request
    }

    pub(super) fn complete_fill(&mut self, token: u64, outcome: LoginFillOutcome) -> bool {
        if self.login_fill.pending != Some(self.request(token)) {
            return false;
        }
        self.login_fill.pending = None;
        self.login_fill.outcome = Some(outcome);
        true
    }
}

impl ZzClawTermApp {
    pub(in crate::features) fn fill_browser_credentials(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.browser.get_mut(id) else {
            return;
        };
        if tab.fill_gate() != FillGate::Ready {
            return;
        }
        let request = tab.begin_fill();
        if !tab.helper.as_ref().is_some_and(|helper| {
            helper
                .send(BrowserCommand::FillLogin {
                    token: request.token,
                })
                .is_ok()
        }) {
            tab.complete_fill(request.token, LoginFillOutcome::Failed);
            self.shell.set_status(t!("browser.fillFailed").to_string());
        } else {
            let id = id.to_owned();
            let timeout = cx.background_executor().timer(TIMEOUT);
            cx.spawn(async move |this, cx| {
                timeout.await;
                let _ = this.update(cx, |app, cx| {
                    if let Some(tab) = app.browser.get_mut(&id)
                        && tab.login_fill.pending == Some(request)
                        && tab.complete_fill(request.token, LoginFillOutcome::Failed)
                    {
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::FillGate;
    use crate::features::browser::{BrowserCredentials, BrowserFeature, BrowserTab};
    use zzclawterm_browser::{
        BrowserEvent,
        protocol::{LoginFillOutcome, capability},
    };

    fn loaded() -> BrowserTab {
        let mut tab = BrowserTab::new("console".into(), "https://LOCALHOST:443/admin".into());
        tab.visible = true;
        tab.initialized = true;
        tab.navigation = 1;
        tab.url = "https://localhost/login".into();
        tab.settle_credentials(Some(BrowserCredentials {
            username: "demo".into(),
            password: "example".into(),
        }));
        tab.credentials_sent = true;
        BrowserFeature::apply_event(
            &mut tab,
            BrowserEvent::Ready {
                protocol: zzclawterm_browser::PROTOCOL_VERSION,
                runtime: "fixture".into(),
                scale_milli: 1000,
                capabilities: vec![capability::LOGIN_FILL.into()],
            },
        );
        tab
    }

    #[test]
    fn only_a_live_visible_negotiated_page_with_current_credentials_can_fill() {
        let mut tab = loaded();
        assert_eq!(tab.check_fill(true), FillGate::Ready);
        assert_eq!(tab.check_fill(false), FillGate::NoPage);
        tab.visible = false;
        assert_eq!(tab.check_fill(true), FillGate::NoPage);
        tab.visible = true;
        tab.loading = true;
        assert_eq!(tab.check_fill(true), FillGate::NoPage);
        tab.loading = false;
        tab.error = Some("load".into());
        assert_eq!(tab.check_fill(true), FillGate::PageFailed);
        tab.error = None;
        tab.credentials_sent = false;
        assert_eq!(tab.check_fill(true), FillGate::NoCredentials);
        tab.credentials_sent = true;
        tab.await_credentials();
        assert_eq!(tab.check_fill(true), FillGate::NoCredentials);
        tab.settle_credentials(None);
        assert_eq!(tab.check_fill(true), FillGate::NoCredentials);
        BrowserFeature::apply_event(
            &mut tab,
            BrowserEvent::Ready {
                protocol: zzclawterm_browser::PROTOCOL_VERSION,
                runtime: "legacy".into(),
                scale_milli: 1000,
                capabilities: Vec::new(),
            },
        );
        assert_eq!(tab.check_fill(true), FillGate::Unsupported);
    }

    #[test]
    fn redirects_and_old_responses_never_authorize_the_next_document() {
        let mut tab = loaded();
        let old = tab.begin_fill();
        assert_eq!(tab.check_fill(true), FillGate::Busy);
        BrowserFeature::apply_event(
            &mut tab,
            BrowserEvent::LoadingStarted {
                url: "https://localhost:444/login".into(),
                navigation: 2,
            },
        );
        assert!(!tab.complete_fill(old.token, LoginFillOutcome::Filled));
        tab.loading = false;
        assert_eq!(tab.check_fill(true), FillGate::ForeignOrigin);
        tab.url = tab.origin_url.clone();
        let current = tab.begin_fill();
        assert!(!tab.complete_fill(old.token, LoginFillOutcome::Filled));
        assert!(tab.complete_fill(current.token, LoginFillOutcome::Failed));
        assert!(!tab.complete_fill(current.token, LoginFillOutcome::Filled));
        assert_eq!(tab.login_fill.outcome, Some(LoginFillOutcome::Failed));
        let request = tab.begin_fill();
        tab.generation += 1;
        assert!(!tab.complete_fill(request.token, LoginFillOutcome::Filled));
    }
}
