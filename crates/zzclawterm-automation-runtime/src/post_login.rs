//! Lower a saved login policy to the same bounded interpreter as user scripts.
//! Credential references stay outside the source and are resolved by desktop.
use std::fmt::Write;

use zzclawterm_core::models::connection::validation::{
    ConnectionValidationError, validate_post_login_delay, validate_post_login_steps,
};
use zzclawterm_core::quick_command_script::{plan_literal_quick_command, plan_quick_command};
use zzclawterm_core::{ConnectionPostLogin, PostLoginCandidate, PostLoginMatchMode, PostLoginSend};

pub struct LoginPlan<'a> {
    pub source: String,
    pub secrets: Vec<(String, &'a PostLoginSend)>,
}

pub fn plan(config: &ConnectionPostLogin) -> Result<LoginPlan<'_>, ConnectionValidationError> {
    let invalid = ConnectionValidationError::PostLoginInteractiveRulesInvalid;
    validate_post_login_delay(config.delay_ms)?;
    validate_post_login_steps(true, &config.steps)?;
    let mut source = String::from("let s = attach(\"target\");\n");
    let mut secrets = Vec::new();
    if config.delay_ms > 0 {
        writeln!(source, "sleep({});", config.delay_ms).unwrap();
    }
    for (n, step) in config.steps.iter().enumerate() {
        if step.candidates[0].match_mode == PostLoginMatchMode::Immediate {
            send(&mut source, &mut secrets, &step.candidates[0])?;
        } else {
            // Validate patterns outside try. Only a wait timeout may skip an
            // optional step; transport and credential failures must stop it.
            write!(source, "let patterns{n} = [").unwrap();
            for (index, candidate) in step.candidates.iter().enumerate() {
                if index > 0 {
                    source.push(',');
                }
                source.push_str(match candidate.match_mode {
                    PostLoginMatchMode::Text => "text(",
                    PostLoginMatchMode::Regex => "regex(",
                    PostLoginMatchMode::Immediate => return Err(invalid),
                });
                quote(&mut source, &candidate.pattern)?;
                source.push(')');
            }
            source.push_str("];\n");
            if step.optional {
                writeln!(source, "let choice{n} = -1;\ntry {{").unwrap();
            } else {
                source.push_str("let ");
            }
            writeln!(
                source,
                "choice{n} = wait_any(s, patterns{n}, {}).index;",
                step.timeout_ms
            )
            .unwrap();
            if step.optional {
                source.push_str("} catch err { if err.kind != \"Timeout\" { fail(err.kind); } }\n");
            }
            for (index, candidate) in step.candidates.iter().enumerate() {
                writeln!(source, "if choice{n} == {index} {{").unwrap();
                send(&mut source, &mut secrets, candidate)?;
                source.push_str("}\n");
            }
        }
        if source.len() > crate::syntax::MAX_SOURCE_BYTES {
            return Err(invalid);
        }
    }
    Ok(LoginPlan { source, secrets })
}

fn send<'a>(
    source: &mut String,
    secrets: &mut Vec<(String, &'a PostLoginSend)>,
    candidate: &'a PostLoginCandidate,
) -> Result<(), ConnectionValidationError> {
    if let PostLoginSend::Literal(text) = &candidate.send {
        let chunks = if candidate.interpret_escapes {
            plan_quick_command(text, candidate.append_enter)
        } else {
            plan_literal_quick_command(text, candidate.append_enter)
        };
        for chunk in chunks {
            if !chunk.delay.is_zero() {
                writeln!(source, "sleep({});", chunk.delay.as_millis()).unwrap();
            }
            if !chunk.bytes.is_empty() {
                source.push_str("send(s, ");
                quote(
                    source,
                    std::str::from_utf8(&chunk.bytes)
                        .map_err(|_| ConnectionValidationError::PostLoginInteractiveRulesInvalid)?,
                )?;
                source.push_str(");\n");
            }
        }
    } else {
        let alias = format!("login_{}", secrets.len());
        let command = if candidate.append_enter {
            "sendln"
        } else {
            "send"
        };
        writeln!(source, "{command}(s, secret(\"{alias}\"));").unwrap();
        secrets.push((alias, &candidate.send));
    }
    Ok(())
}

fn quote(source: &mut String, text: &str) -> Result<(), ConnectionValidationError> {
    source.push('"');
    for ch in text.chars() {
        match ch {
            '\n' => source.push_str("\\n"),
            '\r' => source.push_str("\\r"),
            '\t' => source.push_str("\\t"),
            '\\' => source.push_str("\\\\"),
            '"' => source.push_str("\\\""),
            c if c.is_control() => {
                return Err(ConnectionValidationError::PostLoginInteractiveRulesInvalid);
            }
            c => source.push(c),
        }
    }
    source.push('"');
    Ok(())
}
