//! The wire's line from the person at the board: one line told to every agent that is working.
//!
//! An agent is working when it is running - see [`direct::running_agents`] - on a card that is
//! not in the board's done column: a finished card's agent has nothing left to be told. The
//! line is kept with the broadcasts as well, signed [`PERSON_HANDLE`], so an agent started
//! later reads it as it reads every other line of the wire.
//!
//! Each agent is typed the line as it is, with nothing in front of it: it is the person
//! speaking, in the box the person speaks to the agent in.

use std::path::Path;

use anyhow::{Result, bail};

use super::{broadcasts, direct, handles};
use crate::moontasks::store::{self, ColumnId};

/// What a line from the person at the board is signed with in the broadcasts' file.
pub const PERSON_HANDLE: &str = "you";

/// The column whose cards' agents are left untold, by the id it has on a board that started
/// from the defaults - the reckoning of [`store::RELEASES_SHELLS_IN`].
pub const LEAVES_AGENTS_UNTOLD_IN: &str = "done";

/// One running agent of a card that is not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingAgent {
    /// The handle of its task, which is what the person knows it by.
    pub handle: String,
    /// The shell it is in, by the id the moon holding it knows it under.
    pub terminal_id: String,
    /// The process of that moon.
    pub held_by: u32,
}

/// Who a line went to, and who it did not reach.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// The handles of the tasks whose agents were told, one for each agent.
    pub told: Vec<String>,
    /// The agents the line could not be handed to, each with the reason.
    pub untold: Vec<String>,
}

/// Every agent of the board that is working, in the order the board reads its tasks.
pub fn list_working_agents(repo_path: &Path) -> Result<Vec<WorkingAgent>> {
    let done = ColumnId::new(LEAVES_AGENTS_UNTOLD_IN);
    let folders = store::list_task_ids(repo_path)?;
    let mut working = Vec::new();
    for folder in &folders {
        let metadata = store::read_task(repo_path, folder)?;
        if metadata.status.as_ref() == Some(&done) {
            continue;
        }
        for agent in direct::running_agents(&metadata) {
            working.push(WorkingAgent {
                handle: handles::handle_of(folder, &folders),
                terminal_id: agent.terminal_id,
                held_by: agent.held_by,
            });
        }
    }
    Ok(working)
}

/// Tell every working agent a line, and keep it with the broadcasts.
///
/// `tell` types the line into one agent's shell. An agent it fails on is named in what comes
/// back and the rest are still told: a line half the board has read is not taken back by
/// stopping at the first shell that refused it.
pub fn tell_working_agents(
    repo_path: &Path,
    message: &str,
    tell: impl Fn(&WorkingAgent, &str) -> Result<()>,
) -> Result<Told> {
    let line = super::one_line(message)?.trim();
    let working = list_working_agents(repo_path)?;
    if working.is_empty() {
        bail!("no agent is working on a card outside the done column, so nobody was told");
    }
    broadcasts::post(repo_path, PERSON_HANDLE, line)?;

    let mut told = Told::default();
    for agent in &working {
        match tell(agent, line) {
            Ok(()) => told.told.push(agent.handle.clone()),
            Err(error) => told.untold.push(format!("@{}: {error:#}", agent.handle)),
        }
    }
    Ok(told)
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, fs, path::PathBuf};

    use super::*;
    use crate::{
        api::AgentKind,
        moontasks::store::{ColumnEnd, TaskResource, TaskResourceKind},
    };

    /// A pid nothing is running under: higher than any pid a system hands out.
    const PID_OF_NOTHING: u32 = 4_194_303;

    fn temp_repo(name: &str) -> PathBuf {
        let repo = std::env::temp_dir().join(format!(
            "moontasks-wire-to-working-{}-{name}-{}",
            std::process::id(),
            store::new_uuid()
        ));
        fs::create_dir_all(store::tasks_root(&repo)).expect("failed to create the board");
        repo
    }

    /// A card in a column, with an agent in a shell the moon of `held_by` holds.
    fn card_with_an_agent(repo: &Path, title: &str, column: &str, held_by: u32) -> String {
        let task_id = store::create_task(repo, title, &ColumnId::new(column), ColumnEnd::Bottom)
            .expect("failed to create the card");
        let mut metadata = store::read_task(repo, &task_id).expect("failed to read the card");
        metadata.resources.push(TaskResource {
            id: "run".to_string(),
            kind: TaskResourceKind::Agent,
            agent: AgentKind::Claude,
            file_path: None,
            terminal_id: Some(format!("shell of {title}")),
            terminal_owner: Some(held_by),
            agent_session_id: None,
            name: None,
            started_at_unix: 0,
            started_by_hook: None,
            for_review: None,
        });
        store::write_task(repo, &task_id, &metadata).expect("failed to write the card");
        task_id
    }

    fn kept(repo: &Path) -> String {
        fs::read_to_string(broadcasts::file_path(repo)).unwrap_or_default()
    }

    #[test]
    fn only_running_agents_of_cards_that_are_not_done_are_working() {
        let repo = temp_repo("working");
        let this_process = std::process::id();
        card_with_an_agent(&repo, "Fix the races", "in_progress", this_process);
        card_with_an_agent(&repo, "Bing bong", "done", this_process);
        card_with_an_agent(&repo, "Its moon is gone", "in_progress", PID_OF_NOTHING);
        card_with_an_agent(&repo, "Waiting its turn", "todo", this_process);

        let working = list_working_agents(&repo).expect("expected the working agents");
        let mut handles: Vec<&str> = working.iter().map(|agent| agent.handle.as_str()).collect();
        handles.sort_unstable();

        assert_eq!(handles, ["fix-the-races", "waiting-its-turn"]);
    }

    #[test]
    fn a_line_is_typed_as_it_is_to_each_working_agent_and_kept_signed_by_the_person() {
        let repo = temp_repo("told");
        let this_process = std::process::id();
        card_with_an_agent(&repo, "Fix the races", "in_progress", this_process);
        card_with_an_agent(&repo, "Bing bong", "done", this_process);
        let typed = RefCell::new(Vec::new());

        let told = tell_working_agents(&repo, "  pull main before you continue ", |agent, line| {
            typed
                .borrow_mut()
                .push((agent.terminal_id.clone(), line.to_string()));
            Ok(())
        })
        .expect("expected the line to be told");

        assert_eq!(told.told, ["fix-the-races"]);
        assert!(told.untold.is_empty());
        assert_eq!(
            typed.into_inner(),
            [(
                "shell of Fix the races".to_string(),
                "pull main before you continue".to_string()
            )]
        );
        assert!(
            kept(&repo).ends_with(" @you: pull main before you continue\n"),
            "{:?}",
            kept(&repo)
        );
    }

    #[test]
    fn an_agent_that_could_not_be_told_is_named_and_the_others_are_still_told() {
        let repo = temp_repo("untold");
        let this_process = std::process::id();
        card_with_an_agent(&repo, "Fix the races", "in_progress", this_process);
        card_with_an_agent(&repo, "Speed up diffs", "in_progress", this_process);

        let told = tell_working_agents(&repo, "stop", |agent, _| {
            if agent.handle == "fix-the-races" {
                bail!("its shell has gone");
            }
            Ok(())
        })
        .expect("expected the line to be told");

        assert_eq!(told.told, ["speed-up-diffs"]);
        assert_eq!(told.untold, ["@fix-the-races: its shell has gone"]);
    }

    #[test]
    fn a_line_nobody_is_working_to_hear_and_a_line_that_is_not_one_are_refused() {
        let repo = temp_repo("refused");
        let this_process = std::process::id();
        card_with_an_agent(&repo, "Bing bong", "done", this_process);
        let never = |_: &WorkingAgent, _: &str| -> Result<()> { panic!("nobody is to be told") };

        assert!(tell_working_agents(&repo, "anyone?", never).is_err());
        card_with_an_agent(&repo, "Fix the races", "in_progress", this_process);
        assert!(tell_working_agents(&repo, "one\ntwo", never).is_err());
        assert!(tell_working_agents(&repo, "   ", never).is_err());

        assert_eq!(kept(&repo), "");
    }
}
