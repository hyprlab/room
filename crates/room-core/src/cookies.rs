//! The server's cookies, kept as a browser keeps them, so the app is the
//! same "browser" to Room across restarts: the session (CSRF token, the
//! guest key that ties a guest to their attendee) and the remember-me
//! cookie that keeps an account signed in. One server per jar, so domain
//! and path don't need matching.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Jar(pub BTreeMap<String, String>);

impl Jar {
    /// Takes in one `Set-Cookie` header: set, or removed when it expires.
    pub fn take(&mut self, header: &str) {
        let mut parts = header.split(';');
        let Some((name, value)) = parts.next().and_then(|p| p.split_once('=')) else { return };
        let (name, value) = (name.trim().to_owned(), value.trim().trim_matches('"').to_owned());
        let gone = parts.any(|attr| {
            let attr = attr.trim().to_ascii_lowercase();
            attr == "max-age=0" || attr.starts_with("max-age=-") || attr.starts_with("expires=thu, 01 jan 1970")
        });
        if gone || value.is_empty() {
            self.0.remove(&name);
        } else {
            self.0.insert(name, value);
        }
    }

    /// The `Cookie` header to send, if there is anything to send.
    pub fn header(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| self.0.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::Jar;

    #[test]
    fn keeps_and_drops_cookies_as_a_browser_does() {
        let mut jar = Jar::default();
        jar.take("session=abc.def; HttpOnly; Path=/; SameSite=Lax");
        jar.take("remember_token=7|x; Expires=Sat, 05 Dec 2027 10:00:00 GMT; Path=/");
        assert_eq!(jar.header().as_deref(), Some("remember_token=7|x; session=abc.def"));
        jar.take("remember_token=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Max-Age=0; Path=/");
        assert_eq!(jar.header().as_deref(), Some("session=abc.def"));
        jar.take("session=; Max-Age=0");
        assert_eq!(jar.header(), None);
    }
}
