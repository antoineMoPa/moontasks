//! Profiles - public personal account, never credentials.
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct ProfileView {
    pub profile_namespace: String,
    pub id: Option<String>,
    pub login: Option<String>,
    /// The Unix user this person's shells and agents run as, on a server that gives each
    /// person one.
    #[serde(default)]
    pub unix_user: Option<String>,
    /// Whether this server lets nobody past the Account pane before they sign in.
    #[serde(default)]
    pub sign_in_required: bool,
    pub device_flow: bool,
}
impl ProfileView {
    /// Whether the Account pane's sign-in is all a window may show: the server lets nobody
    /// further before they sign in, and whoever this is has not. Everything else it could ask
    /// for would be refused.
    pub fn only_sign_in_is_offered(&self) -> bool {
        self.sign_in_required && !self.has_signed_in()
    }
    /// Whether whoever this is has signed in to this server, which is what the Account pane
    /// goes by to offer the sign-in or the disconnect. The server names a login only then.
    ///
    /// Not whether an account is connected - `id`: an account that signed in while the server
    /// gave nobody a Unix user is still connected to one that now does, and signs in again to
    /// be given its own.
    pub fn has_signed_in(&self) -> bool {
        self.login.is_some()
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct DeviceView {
    pub flow_id: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_sign_in_is_offered_until_someone_signs_in_where_that_is_required() {
        let seen_by = |sign_in_required: bool, login: Option<&str>| ProfileView {
            profile_namespace: "key:1".into(),
            id: login.map(|_| "42".into()),
            login: login.map(Into::into),
            unix_user: login
                .filter(|_| sign_in_required)
                .map(|login| format!("moon-{login}")),
            sign_in_required,
            device_flow: true,
        };
        assert!(seen_by(true, None).only_sign_in_is_offered());
        assert!(!seen_by(true, Some("alice")).only_sign_in_is_offered());
        // A server that runs everyone as itself is used without an account, as it always was.
        assert!(!seen_by(false, None).only_sign_in_is_offered());
        assert!(!seen_by(false, Some("alice")).only_sign_in_is_offered());
    }
}
