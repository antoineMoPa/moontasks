//! What a hook's runs printed, kept once they are gone, and the trace of one opened from its
//! hook's `past sessions`.
//!
//! An agent keeps a transcript of its own, which is what is read back - see
//! [`crate::agent_sessions::read_session_trace`]. Nothing of a shell or a harness's command
//! outlives its pty, so what a hook's run prints is written down as it prints it, under
//! `.moontasks/hooks/outputs/`: `<run>.txt`, and `<run>.json` for a run no card records. An
//! agent with no transcript moon reads is read by what it printed too.

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

use anyhow::{Context, Result, bail};

use super::{
    HookRunTrace, KeptHookRun, OUTPUTS_DIR_NAME,
    files::{ensure_plain_file_name, hooks_dir},
    runner::write_log_line,
};
use crate::{
    agent_sessions::{AgentHome, read_session_trace},
    api::{AgentKind, AppState},
    moontasks::{service, store},
    terminal::{Shown, TerminalSession},
};

/// How many runs' outputs a board keeps: a week of an hourly schedule.
const OUTPUTS_KEPT: usize = 200;

/// A run whose output is being written down.
struct OpenOutput {
    repo_path: PathBuf,
    run_id: String,
    /// Held past the registry letting go of it: a command that ends between two looks has
    /// printed all it will by the second.
    session: Arc<TerminalSession>,
    written_to: u64,
}

static OPEN_OUTPUTS: Mutex<BTreeMap<String, OpenOutput>> = Mutex::new(BTreeMap::new());

fn outputs_dir(repo_path: &Path) -> PathBuf {
    hooks_dir(repo_path).join(OUTPUTS_DIR_NAME)
}

fn output_path(repo_path: &Path, run_id: &str, extension: &str) -> Result<PathBuf> {
    ensure_plain_file_name(run_id)?;
    Ok(outputs_dir(repo_path).join(format!("{run_id}.{extension}")))
}

/// Keep what a hook's run prints from here on. `unrecorded` is the run as `past sessions` lists
/// it, for one that is on no card's record. The run goes on all the same if it cannot be kept,
/// and the log says so.
pub(crate) fn keep_output_of_run(
    state: &AppState,
    repo_path: &Path,
    terminal_id: &str,
    run_id: &str,
    unrecorded: Option<&KeptHookRun>,
) {
    if let Err(error) = start_keeping_output(state, repo_path, terminal_id, run_id, unrecorded) {
        write_log_line(
            repo_path,
            &format!("could not keep what {run_id} prints: {error:#}"),
        );
    }
}

fn start_keeping_output(
    state: &AppState,
    repo_path: &Path,
    terminal_id: &str,
    run_id: &str,
    unrecorded: Option<&KeptHookRun>,
) -> Result<()> {
    let dir = outputs_dir(repo_path);
    std::fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    prune_outputs(&dir);
    if let Some(run) = unrecorded {
        let path = output_path(repo_path, run_id, "json")?;
        std::fs::write(&path, serde_json::to_string_pretty(run)?)
            .with_context(|| format!("failed to write {}", path.display()))?;
    }
    if let Some(session) = state.terminals.get(terminal_id)
        && let Ok(mut open) = OPEN_OUTPUTS.lock()
    {
        let output = OpenOutput {
            repo_path: repo_path.to_path_buf(),
            run_id: run_id.to_string(),
            session,
            written_to: 0,
        };
        open.insert(terminal_id.to_string(), output);
    }
    Ok(())
}

/// Write down what the open runs have printed since the last look, and let go of the ones that
/// are over.
pub(super) fn write_outputs_of_open_runs() {
    let Ok(mut open) = OPEN_OUTPUTS.lock() else {
        return;
    };
    open.retain(|_, output| {
        // Asked first: what is printed before a run is over is there to be read after.
        let is_over = output.session.is_over();
        if let Err(error) = write_output(output) {
            write_log_line(
                &output.repo_path,
                &format!("could not keep what {} printed: {error:#}", output.run_id),
            );
            return false;
        }
        !is_over
    });
}

fn write_output(output: &mut OpenOutput) -> Result<()> {
    let printed_to = output.session.scrollback.lock().unwrap().last_sequence();
    if printed_to == output.written_to {
        return Ok(());
    }
    let text = output.session.shown(Shown::LastRows(usize::MAX))?;
    let path = output_path(&output.repo_path, &output.run_id, "txt")?;
    // Taken off the board while it ran: its folder is not made again for it.
    std::fs::write(&path, text).with_context(|| format!("failed to write {}", path.display()))?;
    output.written_to = printed_to;
    Ok(())
}

/// The runs no card records, as they were kept.
pub(super) fn list_kept_runs(repo_path: &Path) -> Vec<KeptHookRun> {
    let Ok(entries) = std::fs::read_dir(outputs_dir(repo_path)) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .filter_map(|path| serde_json::from_slice(&std::fs::read(path).ok()?).ok())
        .collect()
}

/// Take away what was kept of a run. Answers whether it was one no card records, which is then
/// gone from `past sessions`.
pub(crate) fn remove_kept_run(repo_path: &Path, run_id: &str) -> Result<bool> {
    if let Ok(mut open) = OPEN_OUTPUTS.lock() {
        open.retain(|_, output| output.run_id != run_id || output.repo_path != repo_path);
    }
    let was_listed = output_path(repo_path, run_id, "json")?.is_file();
    for extension in ["json", "txt", "md"] {
        let path = output_path(repo_path, run_id, extension)?;
        if path.is_file() {
            std::fs::remove_file(&path)
                .with_context(|| format!("failed to remove {}", path.display()))?;
        }
    }
    Ok(was_listed)
}

/// Ready the trace of a hook's run to be read, and answer the file it is in. Starts nothing.
pub fn read_trace_of_hook_run(
    state: &AppState,
    session_id: &str,
    task_id: &str,
    run_id: &str,
) -> Result<HookRunTrace> {
    let works_in = service::folder_of(state, session_id)?;
    let repo_path = store::board_checkout(&works_in)?;
    // A run still going is read up to now.
    write_outputs_of_open_runs();
    let path = match read_agent_trace(&repo_path, task_id, run_id)? {
        Some(trace) => {
            let path = output_path(&repo_path, run_id, "md")?;
            std::fs::create_dir_all(outputs_dir(&repo_path))?;
            std::fs::write(&path, trace)
                .with_context(|| format!("failed to write {}", path.display()))?;
            path
        }
        None => output_path(&repo_path, run_id, "txt")?,
    };
    if !path.is_file() {
        bail!("nothing was kept of what that run printed");
    }
    // From the repo's root where the window reads the board's own checkout, and in full where
    // it is open on a work tree of it.
    let file_path = match path.strip_prefix(&works_in) {
        Ok(relative) => relative,
        Err(_) => path.as_path(),
    };
    Ok(HookRunTrace {
        file_path: file_path.display().to_string(),
    })
}

/// A recorded run's own transcript. `None` for a run no card records, and for an agent with no
/// transcript to read.
fn read_agent_trace(repo_path: &Path, task_id: &str, run_id: &str) -> Result<Option<String>> {
    // A shell's card may have been deleted since; what it printed has not.
    let Ok(metadata) = store::read_task(repo_path, task_id) else {
        return Ok(None);
    };
    let Some(run) = metadata.resources.iter().find(|run| run.id == run_id) else {
        return Ok(None);
    };
    let Some(agent_session_id) = run.agent_session_id.as_deref() else {
        return Ok(None);
    };
    if run.agent == AgentKind::None {
        return Ok(None);
    }
    let Some(home) = AgentHome::of_run(run.started_by.as_ref())? else {
        return Ok(None);
    };
    read_session_trace(run.agent, agent_session_id, &home)
}

/// Take away all but the newest [`OUTPUTS_KEPT`] runs' files.
fn prune_outputs(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut runs: HashMap<String, (SystemTime, Vec<PathBuf>)> = HashMap::new();
    for path in entries.filter_map(|entry| entry.ok()).map(|e| e.path()) {
        let Some(stem) = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
        else {
            continue;
        };
        let written = std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let run = runs
            .entry(stem)
            .or_insert((SystemTime::UNIX_EPOCH, Vec::new()));
        run.0 = run.0.max(written);
        run.1.push(path);
    }
    let mut runs: Vec<(SystemTime, Vec<PathBuf>)> = runs.into_values().collect();
    runs.sort_by_key(|(written, _)| std::cmp::Reverse(*written));
    for path in runs.into_iter().skip(OUTPUTS_KEPT).flat_map(|run| run.1) {
        let _ = std::fs::remove_file(path);
    }
}
