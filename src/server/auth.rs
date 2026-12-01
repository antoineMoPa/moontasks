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
    request.extensions_mut().insert(user);
    next.run(request).await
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
