//! Who the server lets in: a request showing one of this machine's pass keys as a
//! bearer token, from no other site's page. See `crate::server::auth`.

use std::time::Duration;

use reqwest::{
    StatusCode,
    blocking::Client,
    header::{AUTHORIZATION, ORIGIN},
    redirect::Policy,
};

use super::serve;
use crate::pass_keys::of_this_test_run;

/// A client with no key, which follows no redirects so a login's answer can be read as it is.
fn bare_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(Policy::none())
        .build()
        .expect("failed to build the test client")
}

/// The one route that answers the layer alone, so what comes back is the layer's word.
const CHECK: &str = "/api/pass-key";

#[test]
fn the_api_refuses_a_request_without_a_key_and_admits_one_with_a_bearer() {
    let served = serve("auth-api");
    let client = bare_client();
    let key = of_this_test_run().generate();
    let url = format!("{}{CHECK}", served.base_url);

    let without = client.get(&url).send().expect("failed to ask");
    assert_eq!(without.status(), StatusCode::UNAUTHORIZED);
    assert!(
        without
            .text()
            .expect("expected a body")
            .contains("generate-pass-key"),
        "a refusal should say how to get a key"
    );

    let bearer = client
        .get(&url)
        .header(AUTHORIZATION, format!("Bearer {key}"))
        .send()
        .expect("failed to ask");
    assert_eq!(bearer.status(), StatusCode::NO_CONTENT);

    // The public routes need nothing.
    let health = client
        .get(format!("{}/healthz", served.base_url))
        .send()
        .expect("failed to ask");
    assert_eq!(health.status(), StatusCode::OK);
}

/// A route with data behind it, not only the check: every route is behind the one layer.
#[test]
fn a_session_route_is_refused_without_a_key() {
    let served = serve("auth-session");
    let session_id = served.open_session();

    let refused = bare_client()
        .get(format!(
            "{}/api/session/{session_id}/state",
            served.base_url
        ))
        .send()
        .expect("failed to ask");

    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
}

#[test]
fn a_key_of_another_secret_or_a_malformed_authorization_is_refused() {
    let served = serve("auth-wrong");
    let client = bare_client();
    let url = format!("{}{CHECK}", served.base_url);
    let other_secret = std::env::temp_dir().join(format!(
        "moontasks-server-other-secret-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&other_secret);
    let foreign = crate::pass_keys::PassKeys::kept_at(&other_secret)
        .expect("expected a second secret")
        .generate();

    for authorization in [
        format!("Bearer {foreign}"),
        format!("Basic {}", of_this_test_run().generate()),
    ] {
        let refused = client
            .get(&url)
            .header(AUTHORIZATION, authorization.clone())
            .send()
            .expect("failed to ask");
        assert_eq!(
            refused.status(),
            StatusCode::UNAUTHORIZED,
            "{authorization}"
        );
    }
    let _ = std::fs::remove_file(&other_secret);
}

/// A page of another site is refused, key or not - a page on another port of localhost too.
#[test]
fn a_request_from_another_site_s_page_is_refused_whatever_it_carries() {
    let served = serve("auth-origin");
    let client = bare_client();
    let key = of_this_test_run().generate();
    let url = format!("{}{CHECK}", served.base_url);

    let other_origin = client
        .get(&url)
        .header(AUTHORIZATION, format!("Bearer {key}"))
        .header(ORIGIN, "http://localhost:3000")
        .send()
        .expect("failed to ask");
    assert_eq!(other_origin.status(), StatusCode::FORBIDDEN);

    let own_origin = client
        .get(&url)
        .header(AUTHORIZATION, format!("Bearer {key}"))
        .header(ORIGIN, served.base_url.clone())
        .send()
        .expect("failed to ask");
    assert_eq!(own_origin.status(), StatusCode::NO_CONTENT);
}

/// A shell's websocket is behind the same layer: no key is no shell, and a page elsewhere
/// cannot open one with a key it did not make the request with.
#[test]
fn a_shell_socket_is_refused_without_a_key_or_from_another_origin() {
    use tungstenite::{client::IntoClientRequest, http::HeaderValue};

    let served = serve("auth-socket");
    let session_id = served.open_session();
    let socket_url = format!(
        "{}/api/session/{session_id}/terminals/no-such-shell/socket",
        served.base_url.replacen("http://", "ws://", 1)
    );

    let refused_status = |request| match tungstenite::connect(request) {
        Err(tungstenite::Error::Http(response)) => response.status(),
        Err(error) => panic!("expected an HTTP refusal, got {error}"),
        Ok(_) => panic!("expected the upgrade to be refused"),
    };

    let without = socket_url
        .as_str()
        .into_client_request()
        .expect("expected a request");
    assert_eq!(refused_status(without), StatusCode::UNAUTHORIZED);

    let mut other_origin = socket_url
        .as_str()
        .into_client_request()
        .expect("expected a request");
    let headers = other_origin.headers_mut();
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {}", of_this_test_run().generate()))
            .expect("a pass key is a header value"),
    );
    headers.insert(ORIGIN, HeaderValue::from_static("http://evil.example"));
    assert_eq!(refused_status(other_origin), StatusCode::FORBIDDEN);
}

#[test]
fn responses_prevent_caching_framing_and_referrer_leaks() {
    let served = serve("auth-response-headers");
    let client = bare_client();
    for path in ["/", "/healthz", CHECK, "/missing"] {
        let response = client
            .get(format!("{}{path}", served.base_url))
            .send()
            .expect("expected response");
        let headers = response.headers();
        for (name, value) in [
            ("cache-control", "no-store"),
            ("x-frame-options", "DENY"),
            ("x-content-type-options", "nosniff"),
            ("referrer-policy", "same-origin"),
        ] {
            assert_eq!(headers[name], value, "{path}: {name}");
        }
        assert!(
            headers["content-security-policy"]
                .to_str()
                .unwrap()
                .contains("frame-ancestors 'none'")
        );
    }
    let response = served
        .client
        .post(format!("{}{CHECK}", served.base_url))
        .send()
        .expect("expected minted key response");
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
}

/// All route registrations are exercised without credentials, including routes added later.
/// A new endpoint outside the shared authentication layer must fail this check.
#[test]
fn every_registered_api_path_requires_a_key() {
    let served = serve("auth-all-routes");
    let client = bare_client();
    let source = include_str!("../server.rs");
    let mut checked = 0;
    for path in source.split('"').filter(|part| part.starts_with("/api/")) {
        let mut path = path.to_owned();
        while let Some(start) = path.find('{') {
            let end = start + path[start..].find('}').expect("closed route parameter");
            path.replace_range(start..=end, "test");
        }
        let mut recognized = false;
        for method in [
            reqwest::Method::GET,
            reqwest::Method::POST,
            reqwest::Method::DELETE,
        ] {
            let response = client
                .request(method.clone(), format!("{}{path}", served.base_url))
                .send()
                .expect("expected response");
            if response.status() == StatusCode::METHOD_NOT_ALLOWED {
                continue;
            }
            recognized = true;
            assert_eq!(
                response.status(),
                StatusCode::UNAUTHORIZED,
                "{method} {path}"
            );
        }
        assert!(recognized, "no tested method for {path}");
        checked += 1;
    }
    assert!(
        checked > 50,
        "expected to exercise the server's API surface"
    );
}

#[test]
fn every_answer_asks_search_engines_to_leave_the_server_out() {
    let served = serve("auth-robots");
    let client = bare_client();

    // A page anyone may read, and a refusal: both are answers a crawler could be handed.
    for path in ["/", CHECK] {
        let answer = client
            .get(format!("{}{path}", served.base_url))
            .send()
            .expect("failed to ask");
        assert_eq!(
            answer
                .headers()
                .get("x-robots-tag")
                .and_then(|value| value.to_str().ok()),
            Some("noindex, nofollow"),
            "{path} was answered without asking not to be indexed"
        );
    }

    let robots = client
        .get(format!("{}/robots.txt", served.base_url))
        .send()
        .expect("failed to ask for robots.txt");
    assert_eq!(robots.status(), StatusCode::OK);
    assert!(
        robots
            .text()
            .expect("failed to read robots.txt")
            .contains("Disallow: /")
    );
}
