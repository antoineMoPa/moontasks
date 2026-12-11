//! The message a commit goes out with: the one a review request wrote for this branch, or one
//! asked of the agent by `[Use AI]`.

use crate::{commit_suggestion::CommitSuggestion, moontasks::ReviewRequestView, native::app::App};

/// Several reviews' messages as one commit message: every subject first, one per line, so the
/// first line is still a subject and `git log --oneline` reads as the first review's - then
/// every paragraph, a blank line between each.
pub(super) fn join_review_messages_subjects_first(messages: &[CommitSuggestion]) -> String {
    let subjects: Vec<&str> = messages
        .iter()
        .map(|message| message.subject.trim())
        .filter(|subject| !subject.is_empty())
        .collect();
    let paragraphs: Vec<&str> = messages
        .iter()
        .map(|message| message.paragraph.trim())
        .filter(|paragraph| !paragraph.is_empty())
        .collect();
    match paragraphs.is_empty() {
        true => subjects.join("\n"),
        false => format!("{}\n\n{}", subjects.join("\n"), paragraphs.join("\n\n")),
    }
}

impl App {
    /// The key one review's message-writing run goes under, which is also how the pane knows
    /// one is in flight.
    pub(super) fn suggestion_key(session_id: &str) -> String {
        format!("commit-message:{session_id}")
    }

    /// Ask the agent for a message for what is staged.
    pub(super) fn ask_for_commit_message(&mut self, session_id: &str) {
        let key = Self::suggestion_key(session_id);
        if self.tasks.is_busy(&key) {
            return;
        }
        let pane = self.commit_pane(session_id);
        pane.suggestion_asked = true;
        pane.suggestion_error = None;

        let for_call = session_id.to_string();
        let for_apply = session_id.to_string();
        self.tasks.spawn_keyed(
            Some(key),
            move |backend| backend.suggest_commit_message(&for_call),
            move |model, result| {
                let Some(pane) = model.commit_panes.get_mut(&for_apply) else {
                    return;
                };
                match result {
                    Ok(suggestion) => {
                        pane.suggestion = Some(suggestion);
                        pane.suggestion_error = None;
                    }
                    // Its own line under the box rather than the pane's error line: a message
                    // that could not be written stops nothing, and the commit button is still
                    // there for the message the user writes instead.
                    Err(error) => {
                        pane.suggestion = None;
                        pane.suggestion_error = Some(format!("{error}"));
                    }
                }
            },
        );
    }

    /// What one of the board's tasks asked to have looked at in the repo this pane is
    /// committing, if any of them did - see [`crate::moontasks::ReviewRequestView`].
    ///
    /// Found by the repo rather than by the task: a pane is opened on a repo, and which task
    /// wrote the line that sent you there is not something it has to know.
    ///
    /// Several tasks can name the same repo, and their lines all resolve to the same working
    /// copy when the branches they name are checked out nowhere - so the repo alone does not
    /// pick one. The branch the repo is actually on does: that is the work sitting in the pane,
    /// and the line that named that branch is the one that wrote the commit for it. Only when
    /// no line named it does the newest line for the repo stand, which is the single-line case
    /// and the one where there is nothing better to offer.
    ///
    /// A review of a commit already made - one naming `commit:` - is not among them at all: it
    /// is about that commit, not about what is waiting in the working tree to be committed.
    pub(super) fn requested_review_of(&self, session_id: &str) -> Option<&ReviewRequestView> {
        let repo_path = &self
            .model
            .review_ref(session_id)?
            .payload
            .as_ref()?
            .repo_path;
        if let Some(chosen) = self.chosen_review_of(session_id, repo_path) {
            return Some(chosen);
        }
        let for_this_repo: Vec<&ReviewRequestView> = self
            .model
            .review_requests
            .iter()
            .filter(|request| &request.repo_path == repo_path && request.file.commit.is_none())
            .collect();
        // The newest file first: tasks that named the same repo on no branch are told apart by
        // which one wrote its line last, and an older task's line - work committed already -
        // must not be the one standing for the work in the pane.
        let newest = for_this_repo
            .iter()
            .copied()
            .max_by_key(|request| request.written_at_unix)?;
        let Some(branch) = self.branch_of_commit_pane(session_id) else {
            return Some(newest);
        };
        for_this_repo
            .iter()
            .copied()
            .filter(|request| request.branch.as_deref() == Some(branch))
            .max_by_key(|request| request.written_at_unix)
            .or(Some(newest))
    }

    /// The review this session was opened from, by a click on its card or its row, while it is
    /// still a review of this repo's working tree. Whoever clicked it named the work they mean
    /// to commit, which no guess from the repo or its branch can beat - several tasks write
    /// reviews of the same repo.
    fn chosen_review_of(&self, session_id: &str, repo_path: &str) -> Option<&ReviewRequestView> {
        let chosen = self.model.chosen_review_of_session.get(session_id)?;
        self.model.review_requests.iter().find(|request| {
            &request.file.id == chosen
                && request.repo_path == repo_path
                && request.file.commit.is_none()
        })
    }

    /// The line whose commit this pane is about to make, which is the one whose message goes in
    /// the box.
    ///
    /// Narrower than [`Self::requested_review_of`], which answers for the header: a message is
    /// put in someone's box, so the line has to be about this commit and not merely about this
    /// repo. Where no line named the branch, that one answers with the first line for the repo
    /// and this one answers with nothing.
    ///
    /// A line naming a branch the pane is not on is about work that lives somewhere else. Most
    /// often it is work already committed and merged: the branch is checked out nowhere any
    /// more, so the line resolves back onto the main checkout, where the next piece of work is
    /// now being written - and the message for the finished branch would land on it. A line
    /// crossed off by hand is finished with too, whatever branch it names, and so is one whose
    /// commit has been made: what is staged now is the work after it.
    fn requested_commit_of(&self, session_id: &str) -> Option<&ReviewRequestView> {
        let request = self.requested_review_of(session_id)?;
        if !request.pending() || request.committed {
            return None;
        }
        let repo_path = &self
            .model
            .review_ref(session_id)?
            .payload
            .as_ref()?
            .repo_path;
        if self.chosen_review_of(session_id, repo_path).is_some() {
            return Some(request);
        }
        match &request.branch {
            Some(branch) => {
                (Some(branch.as_str()) == self.branch_of_commit_pane(session_id)).then_some(request)
            }
            None => Some(request),
        }
    }

    /// Every commit message still waiting on this repo's working tree, oldest first: the reviews
    /// of it that are in no done column yet - not committed, not about a past commit, not
    /// about another branch - and whose card is on the board and not in its done column.
    /// A file naming no card is on no card to be seen or finished, so it would wait forever.
    ///
    /// What `[concat reviews]` puts in the box, for when several tasks' work is sitting in the
    /// same tree and goes out as one commit.
    pub(super) fn collect_pending_review_messages(
        &self,
        session_id: &str,
    ) -> Vec<CommitSuggestion> {
        let Some(repo_path) = self
            .model
            .review_ref(session_id)
            .and_then(|review| review.payload.as_ref())
            .map(|payload| &payload.repo_path)
        else {
            return Vec::new();
        };
        let branch = self.branch_of_commit_pane(session_id);
        let mut pending: Vec<&ReviewRequestView> = self
            .model
            .review_requests
            .iter()
            .filter(|request| {
                &request.repo_path == repo_path
                    && request.pending()
                    && !request.committed
                    && request.file.commit.is_none()
                    && request.suggestion.is_some()
                    && request
                        .branch
                        .as_deref()
                        .is_none_or(|asked| Some(asked) == branch)
                    && request.names_a_card_on_the_board()
                    && !request.card_is_done()
            })
            .collect();
        pending.sort_by_key(|request| request.written_at_unix);
        pending
            .iter()
            .filter_map(|request| request.suggestion.clone())
            .collect()
    }

    /// The branch the repo a pane is committing is on, once git has been asked. `None` until
    /// then, and on a detached HEAD.
    fn branch_of_commit_pane(&self, session_id: &str) -> Option<&str> {
        self.model
            .commit_panes
            .get(session_id)?
            .state
            .as_ref()?
            .branch_name
            .as_deref()
    }

    /// Put the commit a board task wrote for this repo in the box.
    ///
    /// Straight in the box rather than under it behind `[use]`: that gate is there for a message
    /// a model guessed from the diff, and this one was written by whoever did the work, for this
    /// repo, and is the message meant to be made. It is text like any other once it is there.
    ///
    /// Nothing to do with staging, unlike the message written from the diff - this one does not
    /// come from the diff. It is in the box as soon as git has said which branch the repo is on,
    /// so what is about to be committed is readable while the hunks are still being picked next
    /// door. Not before that: which line wrote this commit is answered by the branch, and a box
    /// that has been filled is not filled over - so filling it a frame early would be filling it
    /// with another task's message and keeping it there.
    pub(super) fn fill_in_the_requested_commit(&mut self, session_id: &str) {
        if self.commit_pane(session_id).state.is_none() {
            return;
        }
        let Some(written) = self
            .requested_commit_of(session_id)
            .and_then(|request| request.suggestion.clone())
        else {
            return;
        };
        let pane = self.commit_pane(session_id);
        // Only ever into an empty box, and each message only ever once - so a message someone
        // is writing is never argued with, and neither is a box they have emptied on purpose.
        // A box still holding, untouched, the message of another review this pane put in is
        // not someone's writing: that review was put in for, and another has been chosen since.
        let holds_only_what_was_put_in = pane
            .requested_commit_put_in
            .as_ref()
            .is_some_and(|put_in| put_in.as_message() == pane.message);
        if pane.requested_commit_put_in.as_ref() == Some(&written)
            || !(pane.message.trim().is_empty() || holds_only_what_was_put_in)
        {
            return;
        }
        pane.message = written.as_message();
        pane.requested_commit_put_in = Some(written);
    }

    /// Drop the message written for what was staged once nothing is staged any more: nothing
    /// staged is a different commit from whatever was staged before it, so the message written
    /// for that one goes with it.
    ///
    /// The pane never asks the agent on its own: an agent run costs money and time, and is
    /// started by `[Use AI]` beside the commit button.
    pub(super) fn forget_suggestion_of_nothing_staged(&mut self, session_id: &str) {
        let pane = self.commit_pane(session_id);
        let Some(state) = &pane.state else {
            return;
        };
        if state.staged_files.is_empty() {
            pane.suggestion = None;
            pane.suggestion_error = None;
            pane.suggestion_asked = false;
        }
    }
}
