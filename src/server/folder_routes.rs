//! The routes the window's own file picker is served by: a folder of this machine's disk
//! listed, and a file picked anywhere on it given a session to be read through.

use axum::{
    Extension, Json,
    extract::{Path as AxumPath, Query, State},
};

use crate::{
    api::{
        AppError, AppState, FolderQuery,
        folders::{
            FilePlaced, FolderListing, NewProjectFolderRequest, PlaceFileRequest, RepoFolderListing,
        },
    },
    service,
};

use super::{mark_activity, run_off_the_async_workers};

/// `GET /api/folder?path=`: the names in one folder, and which of them are folders.
///
/// Any folder the account the shells run as can read, not only the ones under a repo: a
/// picker is for getting to a file wherever it is. That shows a logged-in window nothing its
/// shell tab does not - `ls` there lists the same folders - and it is all this route does:
/// names and kinds, no sizes, no dates, no contents.
pub(super) async fn list_folder(
    State(state): State<AppState>,
    Query(query): Query<FolderQuery>,
) -> Result<Json<FolderListing>, AppError> {
    mark_activity(&state);
    // A folder on a slow disk, or one with a great many entries, is read off the async
    // workers, which also carry every shell's socket.
    let listing = run_off_the_async_workers(move || service::list_folder(&query.path)).await?;
    Ok(Json(listing))
}

/// `GET /api/session/{id}/folder?path=`: one folder of a review's repo, for the tree beside a
/// file tab. Only under the repo, by a path from its root - see [`service::repo_folder`].
pub(super) async fn repo_folder(
    AxumPath(session_id): AxumPath<String>,
    Query(query): Query<FolderQuery>,
    State(state): State<AppState>,
) -> Result<Json<RepoFolderListing>, AppError> {
    mark_activity(&state);
    let listing = crate::server::session_work(state, session_id, move |state, session_id| {
        service::repo_folder(state, session_id, &query.path)
    })
    .await?;
    Ok(Json(listing))
}

/// `POST /api/folder/new-project`: a new folder with a git repo in it, for the launch screen's
/// New project.
pub(super) async fn create_project_folder(
    State(state): State<AppState>,
    Json(request): Json<NewProjectFolderRequest>,
) -> Result<(), AppError> {
    mark_activity(&state);
    run_off_the_async_workers(move || service::create_project_folder(&request.path)).await?;
    Ok(())
}

/// `POST /api/session/place-file`: a session on the project holding a file, and the file's
/// path inside it.
///
/// Nothing a window could not already do in two steps: `/api/session/open` takes any folder,
/// and a session reads and writes the files under its folder. This finds the folder for it.
pub(super) async fn place_file(
    State(state): State<AppState>,
    Extension(user): Extension<super::users::UserId>,
    Json(request): Json<PlaceFileRequest>,
) -> Result<Json<FilePlaced>, AppError> {
    mark_activity(&state);
    let placed = run_off_the_async_workers(move || {
        service::place_file_for_key(&state, &request.path, Some(user.to_string()))
    })
    .await?;
    Ok(Json(placed))
}
