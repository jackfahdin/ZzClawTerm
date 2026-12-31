use std::collections::VecDeque;

use crate::frame::{TerminalFrameEvent, TerminalFramePipeline};
use zzclawterm_core::automation::trigger_matcher::TriggerMatcherSpec;
use zzclawterm_core::terminal_macro::trigger::TriggerMatchMode;
use zzclawterm_recording::pipeline::RecordingWritePipeline;

fn test_pipeline() -> (TerminalFramePipeline, RecordingWritePipeline) {
    let recording = RecordingWritePipeline::spawn(4096);
    let writer = recording.writer();
    (TerminalFramePipeline::spawn(writer), recording)
}

fn events_after_flush(pipeline: &TerminalFramePipeline) -> VecDeque<TerminalFrameEvent> {
    pipeline.flush_for_test();
    let mut collected = VecDeque::new();
    pipeline.drain_events_into(&mut collected, 64);
    collected
}

#[test]
fn trigger_tap_strips_ansi_suppresses_alternate_screen_and_resets_on_rekey() {
    let (pipeline, _recording) = test_pipeline();
    pipeline.ensure_session("s1", "UTF-8", 1000);
    pipeline.set_session_triggers(
        "s1".into(),
        7,
        vec![TriggerMatcherSpec {
            rule_id: "pager".into(),
            match_mode: TriggerMatchMode::Text,
            pattern: "--More--".into(),
            case_sensitive: false,
            ignore_alternate_screen: true,
        }],
    );

    // ANSI SGR colored output still matches after ObservedText normalization.
    pipeline.submit_output("s1", b"\x1b[7m--More--\x1b[0m".to_vec(), "UTF-8", 1000);
    let events = events_after_flush(&pipeline);
    assert!(events.iter().any(|event| matches!(
        event,
        TerminalFrameEvent::TriggerMatched {
            session_id,
            generation: 7,
            rule_id,
        } if session_id == "s1" && rule_id == "pager"
    )));

    // Entering alternate screen suppresses protected rules.
    pipeline.submit_output(
        "s1",
        b"\x1b[?1049h--More--\x1b[?1049l".to_vec(),
        "UTF-8",
        1000,
    );
    let trailing = events_after_flush(&pipeline);
    assert!(
        !trailing
            .iter()
            .any(|event| matches!(event, TerminalFrameEvent::TriggerMatched { .. }))
    );

    // Partial match before reconnect does not combine across RekeySession.
    pipeline.submit_output("s1", b"--Mo".to_vec(), "UTF-8", 1000);
    let _ = events_after_flush(&pipeline);
    pipeline.rekey_session("s1", "s2", "UTF-8", 1000);
    let _ = events_after_flush(&pipeline);
    pipeline.submit_output("s2", b"re--".to_vec(), "UTF-8", 1000);
    let after_rekey = events_after_flush(&pipeline);
    assert!(
        !after_rekey
            .iter()
            .any(|event| matches!(event, TerminalFrameEvent::TriggerMatched { .. }))
    );

    // Full occurrence on rekeyed session still matches.
    pipeline.submit_output("s2", b"--More--".to_vec(), "UTF-8", 1000);
    let events = events_after_flush(&pipeline);
    assert!(events.iter().any(|event| matches!(
        event,
        TerminalFrameEvent::TriggerMatched {
            session_id,
            generation: 7,
            rule_id,
        } if session_id == "s2" && rule_id == "pager"
    )));
}

#[test]
fn trigger_tap_survives_session_transfer_between_pipelines() {
    let (source, _rec_a) = test_pipeline();
    let (target, _rec_b) = test_pipeline();
    source.ensure_session("move-me", "UTF-8", 1000);
    source.set_session_triggers(
        "move-me".into(),
        3,
        vec![TriggerMatcherSpec {
            rule_id: "confirm".into(),
            match_mode: TriggerMatchMode::Regex,
            pattern: r"Continue\? \[y/n\]".into(),
            case_sensitive: false,
            ignore_alternate_screen: true,
        }],
    );

    let session = source
        .take_session_for_transfer("move-me")
        .expect("transfer call succeeded")
        .expect("session present");
    target
        .insert_sessions_from_transfer(vec![("move-me".into(), session)])
        .expect("insert succeeded");
    target.submit_output("move-me", b"Continue? [Y/N]".to_vec(), "UTF-8", 1000);
    let events = events_after_flush(&target);
    assert!(events.iter().any(|event| matches!(
        event,
        TerminalFrameEvent::TriggerMatched {
            session_id,
            generation: 3,
            rule_id,
        } if session_id == "move-me" && rule_id == "confirm"
    )));
}

#[test]
fn a_rule_installed_before_the_session_is_cleared_before_later_output() {
    let (pipeline, _recording) = test_pipeline();
    pipeline.set_session_triggers(
        "pending".into(),
        1,
        vec![TriggerMatcherSpec {
            rule_id: "rule".into(),
            match_mode: TriggerMatchMode::Text,
            pattern: "继续?".into(),
            case_sensitive: true,
            ignore_alternate_screen: true,
        }],
    );
    pipeline.submit_output("pending", "继".as_bytes().to_vec(), "UTF-8", 1000);
    pipeline.flush_for_test();
    pipeline.submit_output("pending", "续?".as_bytes().to_vec(), "UTF-8", 1000);
    pipeline.clear_session_triggers("pending".into());
    pipeline.submit_output("pending", "继续?".as_bytes().to_vec(), "UTF-8", 1000);
    let events = events_after_flush(&pipeline);
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, TerminalFrameEvent::TriggerMatched { .. }))
            .count(),
        1
    );
}
