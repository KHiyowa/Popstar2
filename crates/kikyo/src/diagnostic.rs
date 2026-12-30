use std::io;
use std::path::Path;
use std::sync::Arc;

use kikyo_core::legacy::KeyStroke;
use kikyo_core::{Context, Diagnostics, Input, Time};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::profile::Planes;
use crate::telemetry::Commit;
use crate::typing::Typing;

const SCHEMA: u32 = 1;
const MAX_EVENTS: usize = 8192;
pub const MAX_REPORT_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Event {
    Start {
        planes: Arc<Planes>,
        skipped_steps: u64,
    },
    Replace {
        planes: Arc<Planes>,
    },
    CancelLayers,
    ResetPhysicalState,
    Step {
        at: Time,
        context: Context,
        input: Input,
        ime_keys_enabled: bool,
        captured: bool,
        strokes: Vec<KeyStroke>,
        commits: Vec<Commit>,
        candidates: Diagnostics,
    },
    Hook {
        at: Time,
        context: Context,
        input: Input,
        captured: bool,
    },
    Adapter {
        at: Time,
        generation: u64,
        status: std::borrow::Cow<'static, str>,
        requested: usize,
        accepted: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        os_error: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        windows_input: Option<WindowsInput>,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) struct WindowsInput {
    pub started_at: Time,
    pub keys: Vec<WindowsKey>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct WindowsKey {
    pub virtual_key: u16,
    pub scan_code: u16,
    pub flags: u32,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Report {
    pub schema: u32,
    pub session: u64,
    version: String,
    os: String,
    arch: String,
    pub dropped: u64,
    pub omitted: u64,
    pub ended_with_resident: bool,
    pub notes: Notes,
    events: Vec<Event>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Notes {
    expected: String,
    actual: String,
    reproduction: String,
}

impl Report {
    pub fn new(session: u64) -> Self {
        Self {
            schema: SCHEMA,
            session,
            version: env!("CARGO_PKG_VERSION").into(),
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            dropped: 0,
            omitted: 0,
            ended_with_resident: false,
            notes: Notes::default(),
            events: Vec::new(),
        }
    }

    pub fn push(&mut self, event: Event) {
        if self.events.len() < MAX_EVENTS {
            self.events.push(event);
        } else {
            self.omitted += 1;
        }
    }

    fn replay(&self) -> Result<serde_json::Value, String> {
        if self.schema != SCHEMA {
            return Err(format!("unsupported diagnostic schema {}", self.schema));
        }
        let mut typing = None;
        let mut previous_at = None;
        let mut differences = Vec::new();
        let mut recognition = Vec::new();
        let mut adapter = Vec::new();
        let mut hook_events = 0;
        let mut delivery_shortfalls = 0usize;
        let mut accepted_by_os = 0usize;
        let mut posted_unconfirmed = 0usize;
        let mut discarded_items = 0usize;
        let mut steps = 0;
        let mut skipped_steps = 0;
        let mut outputs = 0;
        for (index, event) in self.events.iter().enumerate() {
            match event {
                Event::Start {
                    planes,
                    skipped_steps: skipped,
                } => {
                    if typing.is_some() {
                        return Err("duplicate replay start".into());
                    }
                    skipped_steps = *skipped;
                    typing = Some(Typing::new(
                        (**planes).clone(),
                        Context {
                            generation: 0,
                            enabled: false,
                        },
                    ));
                }
                Event::Replace { planes } => {
                    if let Some(typing) = &mut typing {
                        typing.replace((**planes).clone());
                    }
                }
                Event::CancelLayers => {
                    if let Some(typing) = &mut typing {
                        typing.cancel_layers();
                    }
                }
                Event::ResetPhysicalState => {
                    if let Some(typing) = &mut typing {
                        typing.reset_physical_state();
                    }
                }
                Event::Step {
                    at,
                    context,
                    input,
                    ime_keys_enabled,
                    captured,
                    strokes,
                    commits,
                    candidates,
                } => {
                    let typing = typing
                        .as_mut()
                        .ok_or("diagnostic steps precede replay start")?;
                    if previous_at.is_some_and(|previous| *at < previous) {
                        return Err(format!("time moved backwards at event {}", index + 1));
                    }
                    previous_at = Some(*at);
                    let (actual_capture, actual_strokes, actual_commits, actual_candidates) =
                        typing.replay_step(*at, *context, *input, *ime_keys_enabled);
                    steps += 1;
                    outputs += strokes.len();
                    recognition.push(json!({
                        "event": index + 1, "us": at, "input": input, "context": context,
                        "captured": captured, "strokes": strokes, "commits": commits, "candidates": candidates,
                    }));
                    if *captured != actual_capture
                        || *strokes != actual_strokes
                        || *commits != actual_commits
                        || *candidates != actual_candidates
                    {
                        differences.push(json!({
                            "event": index + 1, "us": at, "input": input,
                            "recorded": {"captured": captured, "strokes": strokes, "commits": commits, "candidates": candidates},
                            "replayed": {"captured": actual_capture, "strokes": actual_strokes, "commits": actual_commits, "candidates": actual_candidates},
                        }));
                    }
                }
                Event::Adapter {
                    status,
                    requested,
                    accepted,
                    ..
                } => {
                    match status.as_ref() {
                        "send_input" | "ime_control_message" => {
                            accepted_by_os = accepted_by_os.saturating_add(*accepted);
                            delivery_shortfalls = delivery_shortfalls
                                .saturating_add(requested.saturating_sub(*accepted));
                        }
                        "cg_event_posted_unconfirmed" => {
                            posted_unconfirmed = posted_unconfirmed.saturating_add(*accepted);
                            delivery_shortfalls = delivery_shortfalls
                                .saturating_add(requested.saturating_sub(*accepted));
                        }
                        "focus_changed_before_send" | "focus_changed_before_ime_control" => {
                            delivery_shortfalls = delivery_shortfalls.saturating_add(*requested);
                        }
                        _ => {
                            discarded_items =
                                discarded_items.saturating_add(requested.saturating_sub(*accepted))
                        }
                    }
                    adapter.push(json!({"event": index + 1, "observation": event}));
                }
                Event::Hook { .. } => {
                    hook_events += 1;
                    adapter.push(json!({"event": index + 1, "observation": event}));
                }
            }
        }
        Ok(json!({
            "recorded_version": self.version,
            "replay_version": env!("CARGO_PKG_VERSION"),
            "recorded_os": self.os, "recorded_arch": self.arch,
            "steps": steps, "planned_strokes": outputs,
            "hook_events": hook_events,
            "delivery": {
                "accepted_by_os": accepted_by_os,
                "posted_unconfirmed": posted_unconfirmed,
                "shortfall": delivery_shortfalls,
                "discarded_queue_items": discarded_items,
            },
            "replay_started": typing.is_some(),
            "complete": typing.is_some() && self.dropped == 0 && self.omitted == 0 && skipped_steps == 0,
            "dropped": self.dropped, "omitted": self.omitted, "skipped_steps": skipped_steps,
            "ended_with_resident": self.ended_with_resident,
            "notes": self.notes, "differences": differences, "recognition": recognition, "adapter": adapter,
        }))
    }
}

pub(crate) fn read(path: &Path) -> io::Result<Report> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_REPORT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_REPORT_BYTES {
        return Err(io::Error::other("diagnostic report exceeds the size limit"));
    }
    serde_json::from_slice(&bytes).map_err(io::Error::other)
}

pub(crate) fn run(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    let report = read(path)?;
    let result = report.replay()?;
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &result)?;
    writeln!(stdout)?;
    if result["differences"]
        .as_array()
        .is_some_and(|differences| !differences.is_empty())
    {
        return Err("replayed recognition differs from the recording".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{LiveIme, LiveSnapshot, Selection};

    fn planes(profile: &str) -> Planes {
        let (selection, _) = Selection::settings(&format!("profile={profile}")).unwrap();
        let (_, planes, _) = LiveSnapshot::initial(&selection, None, LiveIme::Always.into());
        assert!(planes.active);
        planes
    }
}
