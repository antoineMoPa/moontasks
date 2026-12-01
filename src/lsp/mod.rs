//! Language servers for the files the editor has open: where a definition is, and what can
//! be typed next.
//!
//! A server has to run where the files are. A session may be reviewing a repo on another
//! machine, so a server started in the window would be reading the wrong disk - or no disk
//! at all. So this lives repo-side, exactly as the shells in [`crate::terminal`] do: the
//! servers hang off [`crate::api::AppState`], the window reaches them through
//! [`crate::backend::Backend`], and a `--remote` session gets the same answers over HTTP as
//! a local one gets by calling straight through.
//!
//! The client itself is [`moon_lsp`], which knows nothing about reviews: it takes a
//! [`Workspace`] - a repo root and an opaque key the servers are held under - and answers
//! about files in it. This module is the layer that turns a session into one of those, and
//! [`routes`] is the same thing again over HTTP.

pub(crate) mod routes;

use std::path::{Path, PathBuf};

use anyhow::Result;
use moon_lsp::{LspRegistry, Workspace};

use crate::api::{
    AppState, LspCompletion, LspFileEdit, LspLocation, LspPosition, LspStatus, LspWork,
};

/// The registry of the language servers this process runs, looked for where the user's login
/// shell finds them.
///
/// The servers are told they are talking to this application rather than to the client crate
/// they are reached through: `clientInfo` is what a server writes into its log, and a report
/// about rust-analyzer under a review is only findable if the log says which program was
/// asking.
pub(crate) fn make_registry() -> LspRegistry {
    LspRegistry::new(crate::shell_path::installed_tools_path().to_string()).identifying_as(
        moon_lsp::ClientIdentity::new("moon", env!("CARGO_PKG_VERSION")),
    )
}

/// Ask `question` about the repo of a session.
fn asked_about_the_repo<T>(
    state: &AppState,
    session_id: &str,
    question: impl FnOnce(&LspRegistry, &Workspace<'_>) -> Result<T>,
) -> Result<T> {
    let repo_root = repo_root(state, session_id)?;
    question(&state.lsp, &workspace(session_id, &repo_root))
}

/// The servers are keyed per review session rather than per repo. Two sessions on the same
/// repo get one each: a session is what a window is looking at, and closing it takes its
/// servers with it rather than leaving another window's indexing half done.
fn workspace<'a>(session_id: &'a str, repo_root: &'a Path) -> Workspace<'a> {
    Workspace {
        key: session_id,
        root: repo_root,
    }
}

/// Remember every file outside the repo that this answer names, so the pane can open what the
/// jump landed on. Called with a server's answer on its way back to the window, which is the
/// only moment anything legitimately names a file outside the repo.
pub(crate) fn remember_files_named(
    state: &AppState,
    session_id: &str,
    locations: &[LspLocation],
) -> Result<()> {
    crate::api::with_session(state, session_id, |session| {
        for location in locations {
            session
                .files_named_outside_the_repo
                .remember(&location.file_path);
        }
        Ok(())
    })
}

fn repo_root(state: &AppState, session_id: &str) -> Result<PathBuf> {
    crate::api::with_session(state, session_id, |session| Ok(session.repo_path.clone()))
}

/// Whether a language server is behind this file, and whether it has finished starting.
///
/// The answer is about what is running rather than about what is on disk, so a pane asking
/// as it draws costs nothing but a map read.
pub(crate) fn status(state: &AppState, session_id: &str, file_path: &str) -> LspStatus {
    state.lsp.status(session_id, file_path)
}

/// What every language server running for this session is doing right now, for the status
/// bar along the bottom of the window.
pub(crate) fn working(state: &AppState, session_id: &str) -> Vec<LspWork> {
    state.lsp.working(session_id)
}

/// Tell the server a file is open and what is in it, starting the server if this is the
/// first file of its language.
pub(crate) fn did_open(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    text: &str,
) -> Result<()> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.did_open(repo, file_path, text)
    })
}

/// The whole text again, as it stands.
///
/// **The caller debounces.** On a `--remote` session this is a network round trip, and one
/// per keystroke would flood it - the editor sends this after the typing has paused, not
/// while it is going on.
pub(crate) fn did_change(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    text: &str,
) -> Result<()> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.did_change(repo, file_path, text)
    })
}

/// Tell the server the window is done with a file.
pub(crate) fn did_close(state: &AppState, session_id: &str, file_path: &str) -> Result<()> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.did_close(repo, file_path)
    })
}

/// The places of one kind the server names for the name at this place: where it is defined,
/// where its type is, where it is implemented, or everywhere it is used.
///
/// The answer is also what says which files outside the repo this session may read: a
/// definition in a dependency or in the standard library is a file the pane has to be able to
/// open, and a server answering the person's own question is the only thing that legitimately
/// names one - see [`FilesNamedOutsideTheRepo`].
pub(crate) fn places(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    at: LspPosition,
    which: crate::api::LspPlaces,
) -> Result<Vec<LspLocation>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        let locations = servers.places(repo, file_path, at, which)?;
        remember_files_named(state, session_id, &locations)?;
        Ok(locations)
    })
}

/// The characters the server behind this file said open a completion list on their own.
///
/// Answered without touching a server: the list came out of that server's `initialize`
/// reply and has been sitting on it ever since, so this is a read rather than a question
/// anything waits on. Empty for a file nothing serves and for a server that has not started
/// yet - the window asks once its file is `Ready`, which is when there is a reply to read.
pub(crate) fn trigger_characters(state: &AppState, session_id: &str, file_path: &str) -> Vec<char> {
    state.lsp.trigger_characters(session_id, file_path)
}

/// What the name at this place is called, as the server would rename it.
pub(crate) fn prepare_rename(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    at: LspPosition,
) -> Result<Option<String>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.prepare_rename(repo, file_path, at)
    })
}

/// Everything calling the name at this place `new_name` would change, file by file.
///
/// Unlike a definition, nothing here is remembered as readable: [`moon_lsp`] refuses a rename
/// that would edit a file outside the repo whole, so every file in the answer is one of the
/// repo's own.
pub(crate) fn rename(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    at: LspPosition,
    new_name: &str,
) -> Result<Vec<LspFileEdit>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.rename(repo, file_path, at, new_name)
    })
}

/// The edits that format the whole of one file, indented the way the repo says.
pub(crate) fn format(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    options: moon_lsp::LspFormatting,
) -> Result<Vec<moon_lsp::LspTextEdit>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.format(repo, file_path, options)
    })
}

/// What the server says about the name at this place, as markdown.
pub(crate) fn hover(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    at: LspPosition,
) -> Result<Option<String>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.hover(repo, file_path, at)
    })
}

/// What the server last said is wrong with a file open in it.
pub(crate) fn diagnostics(
    state: &AppState,
    session_id: &str,
    file_path: &str,
) -> Result<Vec<moon_lsp::LspDiagnostic>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        Ok(servers.diagnostics(repo, file_path))
    })
}

/// Tell the server a file open in it was written to disk.
pub(crate) fn did_save(state: &AppState, session_id: &str, file_path: &str) -> Result<()> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.did_save(repo, file_path)
    })
}

/// What the server offers to do to the code at this place.
pub(crate) fn code_actions(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    at: LspPosition,
) -> Result<Vec<moon_lsp::LspCodeAction>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.code_actions(repo, file_path, at)
    })
}

/// The signature of the call around this place.
pub(crate) fn signature_help(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    at: LspPosition,
) -> Result<Option<moon_lsp::LspSignature>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.signature_help(repo, file_path, at)
    })
}

/// What could be typed at this place.
pub(crate) fn completion(
    state: &AppState,
    session_id: &str,
    file_path: &str,
    at: LspPosition,
) -> Result<Vec<LspCompletion>> {
    asked_about_the_repo(state, session_id, |servers, repo| {
        servers.completion(repo, file_path, at)
    })
}
