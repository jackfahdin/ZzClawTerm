//! Match normalized transport output without exposing it to the desktop.
use zzclawterm_core::automation::trigger_matcher::{
    TRIGGER_TAP_WINDOW_BYTES, TriggerMatcherSpec, TriggerTapEngine,
};

use super::frame_events::{
    TerminalFrameEvent, TerminalFrameEventQueue, push_terminal_frame_worker_event,
};

pub(super) struct TriggerTapState {
    generation: u64,
    engine: TriggerTapEngine,
    pending_text: String,
    matched_rules: Vec<String>,
}

impl TriggerTapState {
    pub(super) fn new(generation: u64, specs: &[TriggerMatcherSpec]) -> Option<Self> {
        let engine = TriggerTapEngine::compile(specs);
        (!engine.is_empty()).then_some(Self {
            generation,
            engine,
            pending_text: String::new(),
            matched_rules: Vec::new(),
        })
    }

    pub(super) fn reset_buffer(&mut self) {
        self.pending_text.clear();
        self.matched_rules.clear();
        self.engine.reset_buffer();
    }

    // ObservedText can emit one scalar per callback for ANSI or Unicode.
    // Bound the staging area and scan once per block, not once per scalar.
    pub(super) fn observe(&mut self, mut text: &str, alternate_screen: bool) {
        while !text.is_empty() {
            let free = TRIGGER_TAP_WINDOW_BYTES - self.pending_text.len();
            let cut = text.floor_char_boundary(free.min(text.len()));
            self.pending_text.push_str(&text[..cut]);
            text = &text[cut..];
            if !text.is_empty() {
                self.flush(alternate_screen);
            }
        }
    }

    pub(super) fn flush(&mut self, alternate_screen: bool) {
        for id in self.engine.push(&self.pending_text, alternate_screen) {
            if !self.matched_rules.contains(&id) {
                self.matched_rules.push(id);
            }
        }
        self.pending_text.clear();
    }

    pub(super) fn emit_matches(&mut self, session_id: &str, queue: &TerminalFrameEventQueue) {
        for rule_id in self.matched_rules.drain(..) {
            push_terminal_frame_worker_event(
                queue,
                TerminalFrameEvent::TriggerMatched {
                    session_id: session_id.to_owned(),
                    generation: self.generation,
                    rule_id,
                },
            );
        }
    }
}
