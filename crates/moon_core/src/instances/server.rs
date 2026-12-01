//! Server asks - the socket a `moon serve` answers its shells on: `moon launch`, and what is
//! asked about the agents in the shells it holds - `moon agent start`, `tell` and `view`, and
//! `moon wire post @handle`.
//!
//! A `moon serve` is no window, and is written down as none: no shell is ever sent to it with
//! a file to open or a folder - see [`super::running`]. Its shells are started with its
//! process in [`super::WINDOW_ENV`] all the same, and that is how a command typed in one of
//! them finds this socket, which is named after the process the way a window's is.

use std::{
    os::unix::net::UnixStream,
    sync::{Arc, Mutex},
    thread,
};

use anyhow::{Context, Result};

use super::{
    AgentAsks, Answer, Ask, StartsApplications, answered, launched, listen_on_own_socket,
    not_a_line_of_the_wire, read_ask, remove_records, write_answer,
};
use crate::{
    api::{AgentKind, AppState, OpenSessionRequest},
    moontasks::{StartFolder, StartResourceRequest, TaskResourceKind, wire::typed_line},
    terminal::Shown,
};

/// What a server keeps so its shells can reach it. Dropping it takes the socket away.
pub struct ServerAsks {
    shells: HoldsTheShells,
}

/// Who holds the server's shells, once the server has said - see
/// [`ServerAsks::shells_held_by`].
type HoldsTheShells = Arc<Mutex<Option<AppState>>>;

impl ServerAsks {
    /// Open the server's socket and start answering on it, with `applications` starting what
    /// is asked for.
    pub fn listen(applications: Arc<dyn StartsApplications>) -> Result<Self> {
        let listener = listen_on_own_socket()?;
        let asks = Self {
            shells: Arc::new(Mutex::new(None)),
        };
        let shells = asks.shells.clone();
        thread::Builder::new()
            .name("moon-server-asks".to_string())
            .spawn(move || {
                // One ask per connection, each answered before the next is read, as a
                // window's are: a start is waited on for a second or two, and a shell asks
                // only as fast as somebody types.
                for stream in listener.incoming().flatten() {
                    // Taken out of the lock before the answer, which a start is waited on in.
                    let shells = shells.lock().expect("the shells lock").clone();
                    if let Err(error) = answer(stream, applications.as_ref(), shells.as_ref()) {
                        eprintln!("[moon] could not answer a `moon` ask: {error}");
                    }
                }
            })
            .context("failed to start the thread answering shells")?;
        Ok(asks)
    }

    /// Say which shells this server holds - `state`'s. Until it is said, what is asked about
    /// an agent is refused.
    pub fn shells_held_by(&self, state: AppState) {
        *self.shells.lock().expect("the shells lock") = Some(state);
    }
}

impl Drop for ServerAsks {
    fn drop(&mut self) {
        remove_records(std::process::id());
    }
}

/// How long a connection has to say what it asks. The ask is one line, written as the
/// connection is made.
const ASKED_WITHIN: std::time::Duration = std::time::Duration::from_secs(2);

/// What a server answers everything that is a window's to do with.
const HAS_NO_WINDOW: &str = "this moon is a `moon serve`, which has no window to do that in";

/// Read one ask off a connection and answer it.
fn answer(
    stream: UnixStream,
    applications: &dyn StartsApplications,
    shells: Option<&AppState>,
) -> Result<()> {
    // A connection that asks nothing is hung up on: this thread answers one ask at a time.
    stream.set_read_timeout(Some(ASKED_WITHIN))?;
    let ask = read_ask(&stream)?;
    write_answer(&stream, &answer_to(ask, applications, shells))
}

/// Answer one ask. What is asked about an agent is answered here and now, as a window
/// answers it - see [`AgentAsks`] - and so is a direct message of the wire, which a window
/// leaves for its next frame: a server draws none, and has no Messages to write the line in.
/// Everything that opens something is a window's to do, and is refused.
fn answer_to(ask: Ask, applications: &dyn StartsApplications, shells: Option<&AppState>) -> Answer {
    let about_agents = |ask: &dyn Fn(&dyn AgentAsks) -> Result<Answer>| match shells {
        Some(state) => {
            crate::api::mark_activity(&state.last_activity);
            answered(ask(&ShellAsks { state }))
        }
        None => Answer::Refused {
            reason: "this server answers nothing about agents".to_string(),
        },
    };
    match ask {
        Ask::Launch { command, folder } => launched(applications, &command, &folder),
        Ask::StartAgent {
            repo_path,
            task_id,
            agent,
        } => about_agents(&|agents| {
            let run = agents.start(&repo_path, &task_id, agent)?;
            Ok(Answer::Started { run })
        }),
        Ask::Tell { terminal_id, line } => about_agents(&|agents| {
            agents.tell(&terminal_id, &line)?;
            Ok(Answer::Told)
        }),
        Ask::Shown {
            terminal_id,
            wanted,
        } => about_agents(&|agents| {
            let text = agents.shown(&terminal_id, wanted)?;
            Ok(Answer::Shown { text })
        }),
        Ask::Wire {
            terminal_id,
            sender,
            recipient,
            message,
        } => match not_a_line_of_the_wire(&sender, &recipient, &message) {
            Some(refused) => refused,
            None => about_agents(&|agents| {
                agents.tell(&terminal_id, &typed_line(&sender, &message))?;
                Ok(Answer::Wired)
            }),
        },
        Ask::OpenFile { .. }
        | Ask::StillOpen { .. }
        | Ask::OpenShell { .. }
        | Ask::PickFile { .. } => Answer::Refused {
            reason: HAS_NO_WINDOW.to_string(),
        },
    }
}

/// The agents of a server, as one shell asks after them: what a window's moon does for the
/// window - see `crate::native::agent_asks`.
struct ShellAsks<'asked> {
    state: &'asked AppState,
}

impl AgentAsks for ShellAsks<'_> {
    /// The agent comes up in the repo and unattended, as one a window is asked for does. The
    /// session it is started from is the one on the repo that is no pass key's.
    fn start(&self, repo_path: &str, task_id: &str, agent: AgentKind) -> Result<String> {
        let state = self.state;
        let session_id = crate::sessions::open_session(
            state,
            OpenSessionRequest {
                repo_path: repo_path.to_string(),
                diff_target: None,
                active_commit: None,
            },
        )?
        .session_id;
        let terminal_id = crate::moontasks::service::start_resource(
            state,
            &session_id,
            task_id,
            StartResourceRequest {
                kind: TaskResourceKind::Agent,
                agent,
                opens_in: StartFolder::Repo,
                unattended: true,
                moves_to_in_progress: false,
                harness: None,
            },
        )?;
        state
            .terminals
            .name(&terminal_id)
            .context("the run was started with no name")
    }

    fn tell(&self, terminal_id: &str, line: &str) -> Result<()> {
        self.state.terminals.tell(terminal_id, line)
    }

    fn shown(&self, terminal_id: &str, wanted: Shown) -> Result<String> {
        self.state.terminals.shown(terminal_id, wanted)
    }
}
