//! Who is let through to the API: a request that shows one of this machine's pass keys - see
//! [`crate::pass_keys`] - that has not been kicked out - see [`super::users`] - and comes from
//! no other site.
//!
//! One layer over every protected route rather than a check in each handler, so a route added
//! later is protected by being added, not by someone remembering to.

use std::net::SocketAddr;

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::users::{Admission, UserId, Users};

/// What `Authorization` says before the key.
const BEARER_PREFIX: &str = "Bearer ";

/// What an `Origin` header starts with before the host a browser sent the request from.
const WEB_SCHEMES: &[&str] = &["http://", "https://"];

const NO_KEY: &str = "moon needs a pass key: run `moon generate-pass-key` on the machine the \
server is on, and pass it with --pass-key\n";
const REFUSED_KEY: &str = "that pass key is not valid for this server\n";
const KICKED: &str = "that pass key was kicked out of this server; get a new pass key\n";
const MALFORMED_AUTHORIZATION: &str = "Authorization must be `Bearer <pass key>`\n";
const OTHER_ORIGIN: &str = "moon answers no page of another site\n";
const NOT_SIGNED_IN: &str = "sign in with GitHub from Account first\n";
const ANOTHER_PERSONS_SESSION: &str = "that session is another person's\n";

/// What a pass key alone reaches on a server that gives each person a Unix user: the check of
/// the key itself, and the Account pane's sign-in. Everything else waits for the sign-in,
/// since everything else is done as somebody.
///
/// The disconnect is among them for an account that signed in while the server gave nobody a
/// Unix user: it is connected and has not signed in - see `Profiles::has_signed_in`.
const ROUTES_BEFORE_SIGN_IN: &[&str] = &[
    "/api/pass-key",
    "/api/me",
    "/api/me/github/device",
    "/api/me/github/poll",
    "/api/me/disconnect",
];

/// Apply to the entire router, errors included: a browser pointed at the server must not cache
/// credentials or repository data, or frame an answer in another page.
pub(super) async fn refuse_caching_and_framing(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (
            header::CONTENT_SECURITY_POLICY,
            "frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "same-origin"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

/// The layer: a request with a key this machine made goes on to its route, and one without is
/// answered 401 before the route is reached. One sent from another site's page is answered 403
/// whatever key it carries. One whose key was kicked is answered 401 too.
///
/// The route is told who asked: the [`UserId`] goes in the request's extensions, for the
/// users list to mark the asker and a shell's socket to hear of its user being kicked.
pub(super) async fn require_pass_key(
    State(users): State<Users>,
    State(state): State<crate::api::AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    if !origin_is_this_server(headers, request.uri()) {
        return (StatusCode::FORBIDDEN, OTHER_ORIGIN).into_response();
    }
    let keys = users.keys();
    let Some(authorization) = headers.get(header::AUTHORIZATION) else {
        return (StatusCode::UNAUTHORIZED, NO_KEY).into_response();
    };
    let Some(key) = authorization
        .to_str()
        .ok()
        .and_then(|value| value.strip_prefix(BEARER_PREFIX))
    else {
        return (StatusCode::UNAUTHORIZED, MALFORMED_AUTHORIZATION).into_response();
    };
    let Some(id) = keys.admitted_key_id(key) else {
        return (StatusCode::UNAUTHORIZED, REFUSED_KEY).into_response();
    };
    let user = UserId(id);
    let ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .expect("the server is started with `into_make_service_with_connect_info`")
        .ip();
    let user_agent = request
        .headers()
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    if users.let_in(&user, ip, user_agent) == Admission::Kicked {
        return (StatusCode::UNAUTHORIZED, KICKED).into_response();
    }
    if crate::unix_users::each_person_has_one() {
        let path = request.uri().path();
        if !ROUTES_BEFORE_SIGN_IN.contains(&path) && !users.profiles.has_signed_in(&user) {
            return (StatusCode::FORBIDDEN, NOT_SIGNED_IN).into_response();
        }
        // A session's work is done as the person it was opened for, so it is only asked for
        // by them: what is shared between people - a card's agent - is reached through each
        // one's own session.
        let another_persons = session_named_in(path).is_some_and(|session_id| {
            session_namespace(&state, session_id)
                .is_some_and(|namespace| namespace != users.profiles.namespace(&user))
        });
        if another_persons {
            return (StatusCode::FORBIDDEN, ANOTHER_PERSONS_SESSION).into_response();
        }
    }
    request.extensions_mut().insert(user);
    next.run(request).await
}

/// What every route of a session starts with, before the session's id.
const SESSION_ROUTES: &str = "/api/session/";

/// The session a route is about, by the id in its path. The two routes that open a session
/// have a word there instead, which names no session.
fn session_named_in(path: &str) -> Option<&str> {
    path.strip_prefix(SESSION_ROUTES)?.split('/').next()
}

/// The profile a session was opened within. `None` for an id that names no session, which
/// its route says for itself.
fn session_namespace(state: &crate::api::AppState, session_id: &str) -> Option<String> {
    let held = state.inner.lock().ok()?;
    held.sessions.get(session_id)?.namespace.clone()
}

/// Whether the page a request came from, when it came from one, is this server's. A browser
/// names the page's origin on every websocket and every cross-origin request, so an `Origin`
/// that is not this server's host is another site reaching in - the one way a page elsewhere
/// can open a shell here, since a websocket is not held back by CORS. A request with no
/// `Origin` is not from a page at all: a window, or `curl`.
fn origin_is_this_server(headers: &HeaderMap, uri: &axum::http::Uri) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .or_else(|| uri.authority().map(|authority| authority.as_str()));
    let (Ok(origin), Some(host)) = (origin.to_str(), host) else {
        return false;
    };
    WEB_SCHEMES
        .iter()
        .filter_map(|scheme| origin.strip_prefix(scheme))
        .any(|origin_host| origin_host == host)
}
