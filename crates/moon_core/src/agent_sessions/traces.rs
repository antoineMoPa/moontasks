//! An agent's session read back as text: what it was told, what it said, the tools it called
//! and what they answered - so a run that has ended is read without starting its agent again.
//!
//! Read off the transcript the agent keeps in its own home - see [`super::AgentHome`]. OpenCode
//! keeps none moon reads: its runs are read by what they printed instead.

use std::{
    io::BufRead,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde_json::Value;

use super::{AgentHome, on_disk::collect_jsonl_files};
use crate::api::AgentKind;

/// How much of one tool's input or answer a trace holds. A file an agent read whole is not what
/// its trace is opened for.
const TOOL_TEXT_MAX_CHARS: usize = 4_000;

/// One thing that happened in a session.
#[derive(Debug, PartialEq, Eq)]
enum TraceEntry {
    Told(String),
    Said(String),
    Called { tool: String, input: String },
    Answered(String),
}

/// The session `session_id` of `agent`, as markdown. `None` when the agent has no transcript of
/// it, or one with nothing in it.
pub fn read_session_trace(
    agent: AgentKind,
    session_id: &str,
    home: &AgentHome,
) -> Result<Option<String>> {
    // It names a file, and comes from a record anything may have written.
    let names_a_file = !session_id.is_empty()
        && session_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let Some(home_dir) = home.dir().filter(|_| names_a_file) else {
        return Ok(None);
    };
    home.reading(|| {
        let Some(path) = find_transcript(agent, session_id, &home_dir) else {
            return Ok(None);
        };
        // Agents write while they run, so the last line may be half of one and is passed over.
        let bytes =
            std::fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?;
        let entries = parse_transcript(agent, &bytes);
        Ok((!entries.is_empty()).then(|| write_trace(agent, &path, &entries)))
    })?
}

fn find_transcript(agent: AgentKind, session_id: &str, home: &Path) -> Option<PathBuf> {
    let file_ending_with = |root: PathBuf, ending: String| {
        let mut files = Vec::new();
        collect_jsonl_files(&root, &mut files);
        files.into_iter().find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(&ending))
        })
    };
    match agent {
        // Looked for in every project: a run may have gone in a work tree.
        AgentKind::Claude => std::fs::read_dir(home.join(".claude/projects"))
            .ok()?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path().join(format!("{session_id}.jsonl")))
            .find(|path| path.is_file()),
        AgentKind::Codex => {
            file_ending_with(home.join(".codex/sessions"), format!("-{session_id}.jsonl"))
        }
        AgentKind::Pi => file_ending_with(
            home.join(".pi/agent/sessions"),
            format!("_{session_id}.jsonl"),
        ),
        AgentKind::Minerve => {
            let path = home.join(format!(".minerve/sessions/{session_id}.json"));
            path.is_file().then_some(path)
        }
        AgentKind::OpenCode | AgentKind::None => None,
    }
}

fn parse_transcript(agent: AgentKind, bytes: &[u8]) -> Vec<TraceEntry> {
    let mut entries = Vec::new();
    if agent == AgentKind::Minerve {
        if let Ok(session) = serde_json::from_slice::<Value>(bytes) {
            for message in session["messages"].as_array().into_iter().flatten() {
                read_minerve_message(message, &mut entries);
            }
        }
        return entries;
    }
    for line in bytes.lines().map_while(|line| line.ok()) {
        let Ok(record) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match agent {
            AgentKind::Claude => read_claude_record(&record, &mut entries),
            AgentKind::Codex => read_codex_record(&record, &mut entries),
            AgentKind::Pi => read_pi_record(&record, &mut entries),
            _ => {}
        }
    }
    entries
}

/// The text of a message's content: a string, or parts some of which hold text.
fn join_text_of_content(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// A tool's input as it is read: the text it is, or its JSON over several lines.
fn write_input_as_text(input: &Value) -> String {
    match input {
        Value::String(text) => match serde_json::from_str::<Value>(text) {
            Ok(parsed @ Value::Object(_)) => write_input_as_text(&parsed),
            _ => text.clone(),
        },
        // Most calls are one command, which reads better as itself than as JSON.
        Value::Object(fields) if fields.len() == 1 => match fields.values().next() {
            Some(Value::String(only)) => only.clone(),
            _ => serde_json::to_string_pretty(input).unwrap_or_default(),
        },
        Value::Object(fields) if fields.get("command").is_some_and(Value::is_string) => {
            fields["command"].as_str().unwrap_or_default().to_string()
        }
        Value::Null => String::new(),
        _ => serde_json::to_string_pretty(input).unwrap_or_default(),
    }
}

fn push_told(text: String, entries: &mut Vec<TraceEntry>) {
    // Agents wrap notes of their own - `<environment_context>`, `<command-name>` - as the
    // person's turns.
    if !text.trim().is_empty() && !text.trim_start().starts_with('<') {
        entries.push(TraceEntry::Told(text));
    }
}

fn push_said(text: String, entries: &mut Vec<TraceEntry>) {
    if !text.trim().is_empty() {
        entries.push(TraceEntry::Said(text));
    }
}

fn read_claude_record(record: &Value, entries: &mut Vec<TraceEntry>) {
    if record["isMeta"] == true || record["isSidechain"] == true {
        return;
    }
    let content = &record["message"]["content"];
    match record["type"].as_str() {
        Some("user") => {
            for part in content.as_array().into_iter().flatten() {
                if part["type"] == "tool_result" {
                    entries.push(TraceEntry::Answered(join_text_of_content(&part["content"])));
                }
            }
            push_told(join_text_of_content(content), entries);
        }
        Some("assistant") => {
            for part in content.as_array().into_iter().flatten() {
                match part["type"].as_str() {
                    Some("text") => {
                        push_said(part["text"].as_str().unwrap_or("").to_string(), entries);
                    }
                    Some("tool_use") => entries.push(read_tool_call(&part["name"], &part["input"])),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn read_codex_record(record: &Value, entries: &mut Vec<TraceEntry>) {
    if record["type"] != "response_item" {
        return;
    }
    let item = &record["payload"];
    match item["type"].as_str() {
        Some("message") => match item["role"].as_str() {
            Some("user") => push_told(join_text_of_content(&item["content"]), entries),
            Some("assistant") => push_said(join_text_of_content(&item["content"]), entries),
            _ => {}
        },
        Some("function_call") => entries.push(read_tool_call(&item["name"], &item["arguments"])),
        Some("custom_tool_call") => entries.push(read_tool_call(&item["name"], &item["input"])),
        Some("function_call_output" | "custom_tool_call_output") => {
            entries.push(TraceEntry::Answered(join_text_of_content(&item["output"])));
        }
        _ => {}
    }
}

fn read_pi_record(record: &Value, entries: &mut Vec<TraceEntry>) {
    if record["type"] != "message" {
        return;
    }
    let message = &record["message"];
    match message["role"].as_str() {
        Some("user") => push_told(join_text_of_content(&message["content"]), entries),
        Some("toolResult") => {
            entries.push(TraceEntry::Answered(join_text_of_content(
                &message["content"],
            )));
        }
        Some("assistant") => {
            for part in message["content"].as_array().into_iter().flatten() {
                match part["type"].as_str() {
                    Some("text") => {
                        push_said(part["text"].as_str().unwrap_or("").to_string(), entries);
                    }
                    Some("toolCall") => {
                        entries.push(read_tool_call(&part["name"], &part["arguments"]))
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn read_minerve_message(message: &Value, entries: &mut Vec<TraceEntry>) {
    let text = join_text_of_content(&message["content"]);
    match message["role"].as_str() {
        Some("user") => push_told(text, entries),
        Some("tool") => entries.push(TraceEntry::Answered(text)),
        Some("assistant") => {
            push_said(text, entries);
            for call in message["tool_calls"].as_array().into_iter().flatten() {
                let function = &call["function"];
                entries.push(read_tool_call(&function["name"], &function["arguments"]));
            }
        }
        _ => {}
    }
}

fn read_tool_call(name: &Value, input: &Value) -> TraceEntry {
    TraceEntry::Called {
        tool: name.as_str().unwrap_or("tool").to_string(),
        input: write_input_as_text(input),
    }
}

fn write_trace(agent: AgentKind, path: &Path, entries: &[TraceEntry]) -> String {
    let mut trace = format!(
        "# {} session\n\nRead from `{}`\n",
        agent.label(),
        path.display()
    );
    for entry in entries {
        trace.push('\n');
        match entry {
            TraceEntry::Told(text) => {
                trace.push_str(&format!("## Prompt\n\n{}\n", text.trim_end()));
            }
            TraceEntry::Said(text) => {
                trace.push_str(&format!("## {}\n\n{}\n", agent.label(), text.trim_end()));
            }
            TraceEntry::Called { tool, input } => {
                trace.push_str(&format!("### {tool}\n\n{}", fence_text(input)));
            }
            TraceEntry::Answered(text) => trace.push_str(&fence_text(text)),
        }
    }
    trace
}

/// Text in a fence longer than any run of backticks it holds, cut to
/// [`TOOL_TEXT_MAX_CHARS`].
fn fence_text(text: &str) -> String {
    let text = text.trim_end();
    if text.is_empty() {
        return "(nothing)\n".to_string();
    }
    let mut kept: String = text.chars().take(TOOL_TEXT_MAX_CHARS).collect();
    let left_out = text.chars().count().saturating_sub(TOOL_TEXT_MAX_CHARS);
    if left_out > 0 {
        kept.push_str(&format!("\n… {left_out} more characters"));
    }
    let longest_run = kept
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest_run.max(2) + 1);
    format!("{fence}\n{kept}\n{fence}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn called(tool: &str, input: &str) -> TraceEntry {
        TraceEntry::Called {
            tool: tool.to_string(),
            input: input.to_string(),
        }
    }

    fn expected_entries() -> Vec<TraceEntry> {
        vec![
            TraceEntry::Told("run the tests".to_string()),
            TraceEntry::Said("Running.".to_string()),
            called("Bash", "cargo test"),
            TraceEntry::Answered("ok".to_string()),
        ]
    }

    #[test]
    fn a_claude_transcript_is_read_without_its_notes_and_its_half_written_last_line() {
        let transcript = concat!(
            r#"{"type":"user","isMeta":true,"message":{"content":"caveat"}}"#,
            "\n",
            r#"{"type":"user","message":{"content":"<command-name>/clear</command-name>"}}"#,
            "\n",
            r#"{"type":"user","message":{"content":"run the tests"}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"hm"},{"type":"text","text":"Running."}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"cargo test","description":"Test"}}]}}"#,
            "\n",
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":[{"type":"text","text":"ok"}]}]}}"#,
            "\n",
            r#"{"type":"assist"#,
        );
        assert_eq!(
            parse_transcript(AgentKind::Claude, transcript.as_bytes()),
            expected_entries()
        );
    }

    #[test]
    fn a_codex_rollout_is_read() {
        let transcript = concat!(
            r#"{"type":"response_item","payload":{"type":"message","role":"developer","content":[{"text":"brief"}]}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"run the tests"}]}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Running."}]}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"function_call","name":"Bash","arguments":"{\"command\":\"cargo test\"}"}}"#,
            "\n",
            r#"{"type":"response_item","payload":{"type":"function_call_output","output":"ok"}}"#,
            "\n",
        );
        assert_eq!(
            parse_transcript(AgentKind::Codex, transcript.as_bytes()),
            expected_entries()
        );
    }

    #[test]
    fn a_pi_session_is_read() {
        let transcript = concat!(
            r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"run the tests"}]}}"#,
            "\n",
            r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Running."},{"type":"toolCall","name":"Bash","arguments":{"command":"cargo test"}}]}}"#,
            "\n",
            r#"{"type":"message","message":{"role":"toolResult","content":[{"type":"text","text":"ok"}]}}"#,
            "\n",
        );
        assert_eq!(
            parse_transcript(AgentKind::Pi, transcript.as_bytes()),
            expected_entries()
        );
    }

    #[test]
    fn a_minerve_session_is_read() {
        let session = r#"{"messages":[
            {"role":"system","content":"brief"},
            {"role":"user","content":"run the tests"},
            {"role":"assistant","content":"Running.","tool_calls":[{"function":{"name":"Bash","arguments":"{\"command\":\"cargo test\"}"}}]},
            {"role":"tool","content":"ok"}]}"#;
        assert_eq!(
            parse_transcript(AgentKind::Minerve, session.as_bytes()),
            expected_entries()
        );
    }

    #[test]
    fn a_fence_outlasts_the_backticks_in_what_it_holds() {
        assert_eq!(fence_text("a ``` b"), "````\na ``` b\n````\n");
    }

    #[test]
    fn a_session_id_that_is_no_file_name_reads_nothing() {
        let trace = read_session_trace(AgentKind::Minerve, "../keys", &AgentHome::OfTheServer);
        assert_eq!(trace.expect("expected no error"), None);
    }
}
