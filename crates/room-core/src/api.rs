//! One Room server, spoken to as its own web pages speak to it: the same
//! JSON calls, the session cookie kept in a jar (cookies.rs), and the
//! CSRF token from `/api/v1/hello` sent as X-CSRF with every POST.
//! Refusals come back as the server wrote them, for a person to read.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use reqwest::header::{ACCEPT, COOKIE, SET_COOKIE};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::cookies::Jar;
use crate::models::{
    ChatHistory, ChatMessage, Entry, Hello, Home, Me, Meeting, MeetingConfig, MeetingList, Recordings, Waiting,
};

#[derive(Debug, Clone, thiserror::Error)]
pub enum ApiError {
    /// The server said no, in words (`{"error": ...}`), with its status.
    #[error("{0}")]
    Refused(String, u16),
    #[error("Couldn't reach the server. Check the address and your connection.")]
    Unreachable,
    #[error("That address doesn't answer as a Room server.")]
    NotRoom,
    /// A Room server from before the app's API (docs/API.md).
    #[error(
        "This server runs an older version of Room than the desktop app needs. Its admin can update it, or you can use it in a browser for now."
    )]
    TooOld,
}

impl ApiError {
    pub fn status(&self) -> u16 {
        match self {
            ApiError::Refused(_, status) => *status,
            _ => 0,
        }
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

static USER_AGENT: &str = concat!("Room-Desktop/", env!("CARGO_PKG_VERSION"));

pub struct Server {
    /// The origin, such as https://room.example.com, without a slash.
    pub url: String,
    http: reqwest::Client,
    jar: Mutex<Jar>,
    csrf: Mutex<String>,
}

/// An address as typed (room.example.com, a meeting link, an origin) as the
/// server's origin: https unless it says http, no path.
pub fn origin(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    let with_scheme = if typed.contains("://") { typed.to_owned() } else { format!("https://{typed}") };
    let url = url::Url::parse(&with_scheme).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    Some(format!("{}://{}{}", url.scheme(), url.host_str()?, port))
}

/// A meeting as typed into Join: an ID ("400 000 0001") or a link
/// ("https://room.example.com/j/4000000001?pwd=abc"), as (the link's server,
/// the ID's digits, the link's passcode).
pub fn parse_meeting(typed: &str) -> Option<(Option<String>, String, String)> {
    let typed = typed.trim();
    if typed.contains("/j/") {
        let url =
            url::Url::parse(&if typed.contains("://") { typed.to_owned() } else { format!("https://{typed}") }).ok()?;
        let code: String = url.path().rsplit('/').next()?.chars().filter(char::is_ascii_digit).collect();
        let pwd = url.query_pairs().find(|(k, _)| k == "pwd").map(|(_, v)| v.into_owned()).unwrap_or_default();
        return (!code.is_empty()).then(|| (origin(typed), code, pwd));
    }
    let code: String = typed.chars().filter(char::is_ascii_digit).collect();
    let only_id = typed.chars().all(|c| c.is_ascii_digit() || c == ' ' || c == '-');
    (only_id && code.len() >= 9).then_some((None, code, String::new()))
}

impl Server {
    pub fn new(url: &str, jar: Jar) -> Arc<Self> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("the HTTP client builds");
        Arc::new(Self { url: url.trim_end_matches('/').to_owned(), http, jar: Mutex::new(jar), csrf: Mutex::default() })
    }

    /// The cookies as they stand, to keep for next time.
    pub fn jar(&self) -> Jar {
        self.jar.lock().clone()
    }

    pub fn absolute(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") {
            path.to_owned()
        } else {
            format!("{}{}", self.url, path)
        }
    }

    /// Where LiveKit's signaling is: behind the same address over HTTPS (Caddy
    /// passes /rtc on), else on its own port, as the web app works it out.
    pub fn signal_url(&self, port: u16) -> String {
        match self.url.strip_prefix("https://") {
            Some(host) => format!("wss://{host}"),
            None => {
                let rest = self.url.trim_start_matches("http://");
                let host = rest.rsplit_once(':').map_or(rest, |(h, _)| h);
                format!("ws://{host}:{port}")
            }
        }
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> ApiResult<Value> {
        let cookie = self.jar.lock().header();
        let req = req.header(ACCEPT, "application/json");
        let req = match cookie {
            Some(c) => req.header(COOKIE, c),
            None => req,
        };
        let resp = req.send().await.map_err(|_| ApiError::Unreachable)?;
        {
            let mut jar = self.jar.lock();
            for header in resp.headers().get_all(SET_COOKIE) {
                if let Ok(text) = header.to_str() {
                    jar.take(text);
                }
            }
        }
        let status = resp.status().as_u16();
        let body: Value = match resp.json().await {
            Ok(body) => body,
            Err(_) if status == 404 => return Err(ApiError::Refused("There is nothing at this address.".into(), 404)),
            Err(_) => return Err(ApiError::NotRoom),
        };
        if status >= 400 || body.get("error").is_some() {
            let text = body.get("error").and_then(Value::as_str).unwrap_or("The server refused that.");
            return Err(ApiError::Refused(text.to_owned(), status));
        }
        Ok(body)
    }

    pub async fn get_value(&self, path: &str) -> ApiResult<Value> {
        self.send(self.http.get(self.absolute(path))).await
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> ApiResult<T> {
        let body = self.get_value(path).await?;
        serde_json::from_value(body).map_err(|_| ApiError::NotRoom)
    }

    /// A POST with the session's token. A token the server no longer knows
    /// (its secret changed, the session cookie expired) is fetched again once.
    pub async fn post_value(&self, path: &str, body: &Value) -> ApiResult<Value> {
        if self.csrf.lock().is_empty() {
            self.hello().await?;
        }
        for attempt in 0..2 {
            let token = self.csrf.lock().clone();
            let req = self.http.post(self.absolute(path)).header("X-CSRF", token).json(body);
            match self.send(req).await {
                Err(ApiError::Refused(text, 400)) if attempt == 0 && text.contains("session expired") => {
                    self.hello().await?;
                }
                other => return other,
            }
        }
        unreachable!("the loop returns on its second attempt")
    }

    pub async fn post<T: DeserializeOwned>(&self, path: &str, body: &Value) -> ApiResult<T> {
        let body = self.post_value(path, body).await?;
        serde_json::from_value(body).map_err(|_| ApiError::NotRoom)
    }

    // ———— the account ————

    pub async fn hello(&self) -> ApiResult<Hello> {
        let hello: Hello = match self.get("/api/v1/hello").await {
            Err(ApiError::Refused(_, 404)) => return Err(ApiError::TooOld),
            other => other?,
        };
        if hello.app != "room" {
            return Err(ApiError::NotRoom);
        }
        *self.csrf.lock() = hello.csrf.clone();
        Ok(hello)
    }

    /// The meetings shown on the server's sign-in page.
    pub async fn listed(&self) -> ApiResult<Vec<crate::models::Listed>> {
        let body = self.get_value("/api/v1/listed").await?;
        serde_json::from_value(body["meetings"].clone()).map_err(|_| ApiError::NotRoom)
    }

    pub async fn sign_in(&self, email: &str, password: &str) -> ApiResult<Me> {
        let body = self.post_value("/api/v1/sign-in", &json!({"email": email, "password": password})).await?;
        self.signed_in(body)
    }

    pub async fn sign_up(&self, name: &str, email: &str, password: &str) -> ApiResult<Me> {
        let body = json!({"name": name, "email": email, "password": password});
        let body = self.post_value("/api/v1/sign-up", &body).await?;
        self.signed_in(body)
    }

    fn signed_in(&self, body: Value) -> ApiResult<Me> {
        if let Some(token) = body.get("csrf").and_then(Value::as_str) {
            *self.csrf.lock() = token.to_owned();
        }
        serde_json::from_value(body["me"].clone()).map_err(|_| ApiError::NotRoom)
    }

    /// Emails a link that sets a new password, if `email` has an account;
    /// what to tell the person, which is the same either way.
    pub async fn forgot(&self, email: &str) -> ApiResult<String> {
        let body = self.post_value("/api/v1/forgot", &json!({"email": email})).await?;
        Ok(body["message"].as_str().unwrap_or_default().to_owned())
    }

    pub async fn sign_out(&self) -> ApiResult<()> {
        self.post_value("/api/v1/sign-out", &json!({})).await.map(|_| ())
    }

    // ———— the portal ————

    pub async fn home(&self) -> ApiResult<Home> {
        self.get("/api/v1/home").await
    }

    pub async fn meetings(&self, tab: &str) -> ApiResult<MeetingList> {
        self.get(&format!("/api/v1/meetings?tab={tab}")).await
    }

    pub async fn recordings(&self) -> ApiResult<Recordings> {
        self.get("/api/v1/recordings").await
    }

    /// A new meeting: `{"instant": true}` to start one now, or the schedule
    /// form's fields (topic, start, duration, anytime, passcode, ...).
    pub async fn create_meeting(&self, fields: &Value) -> ApiResult<Meeting> {
        let body = self.post_value("/meetings", fields).await?;
        serde_json::from_value(body["meeting"].clone()).map_err(|_| ApiError::NotRoom)
    }

    /// One of the account's meetings as the schedule form edits it.
    pub async fn meeting(&self, id: i64) -> ApiResult<Meeting> {
        let body = self.get_value(&format!("/meetings/{id}.json")).await?;
        serde_json::from_value(body["meeting"].clone()).map_err(|_| ApiError::NotRoom)
    }

    pub async fn update_meeting(&self, id: i64, fields: &Value) -> ApiResult<Meeting> {
        let body = self.post_value(&format!("/meetings/{id}"), fields).await?;
        serde_json::from_value(body["meeting"].clone()).map_err(|_| ApiError::NotRoom)
    }

    /// A meeting's page: the meeting and its past sessions.
    pub async fn meeting_page(&self, id: i64) -> ApiResult<crate::models::MeetingPage> {
        self.get(&format!("/api/v1/meetings/{id}")).await
    }

    /// A session's report: attendance, polls, recordings.
    pub async fn report(&self, session_id: i64) -> ApiResult<crate::models::Report> {
        self.get(&format!("/api/v1/sessions/{session_id}")).await
    }

    /// The polls written ahead for a meeting, as the meeting sends them.
    pub async fn meeting_polls(&self, id: i64) -> ApiResult<Vec<Value>> {
        let body = self.get_value(&format!("/meetings/{id}/polls")).await?;
        Ok(body["polls"].as_array().cloned().unwrap_or_default())
    }

    pub async fn delete_meeting(&self, id: i64) -> ApiResult<()> {
        self.post_value(&format!("/meetings/{id}/delete"), &json!({})).await.map(|_| ())
    }

    /// The invitation to paste into an email, as the web app copies it.
    pub async fn invitation(&self, id: i64) -> ApiResult<String> {
        let mut req = self.http.get(self.absolute(&format!("/meetings/{id}/invitation")));
        if let Some(cookie) = self.jar.lock().header() {
            req = req.header(COOKIE, cookie);
        }
        let resp = req.send().await.map_err(|_| ApiError::Unreachable)?;
        if !resp.status().is_success() {
            return Err(ApiError::Refused("The invitation couldn't be made.".into(), resp.status().as_u16()));
        }
        resp.text().await.map_err(|_| ApiError::Unreachable)
    }

    /// The settings window's sections; changes go through `post_value`
    /// to the web app's own routes (/settings, /account/..., /admin/...).
    pub async fn settings(&self) -> ApiResult<crate::models::Settings> {
        self.get("/api/v1/settings").await
    }

    /// Settings, Server, Overview, for admins; a meeting there ends with
    /// `post_value("/dashboard/sessions/<id>/end")`.
    pub async fn server_overview(&self) -> ApiResult<crate::models::ServerOverview> {
        self.get("/api/v1/server").await
    }

    /// A file sent as a form's `field`, as the web app's pickers send them.
    pub async fn upload(&self, path: &str, field: &str, name: &str, mime: &str, bytes: Vec<u8>) -> ApiResult<Value> {
        if self.csrf.lock().is_empty() {
            self.hello().await?;
        }
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(name.to_owned())
            .mime_str(mime)
            .map_err(|_| ApiError::Refused("That file can't be sent.".into(), 0))?;
        let form = reqwest::multipart::Form::new().part(field.to_owned(), part);
        let token = self.csrf.lock().clone();
        self.send(self.http.post(self.absolute(path)).header("X-CSRF", token).multipart(form)).await
    }

    /// A file only a signed-in account may fetch, such as a recording.
    pub async fn download(&self, path: &str) -> ApiResult<Vec<u8>> {
        let mut req = self.http.get(self.absolute(path)).timeout(Duration::from_secs(3600));
        if let Some(cookie) = self.jar.lock().header() {
            req = req.header(COOKIE, cookie);
        }
        let resp = req.send().await.map_err(|_| ApiError::Unreachable)?;
        if !resp.status().is_success() {
            return Err(ApiError::Refused("The file couldn't be downloaded.".into(), resp.status().as_u16()));
        }
        Ok(resp.bytes().await.map_err(|_| ApiError::Unreachable)?.to_vec())
    }

    // ———— a meeting ————

    pub async fn meeting_config(&self, code: &str) -> ApiResult<MeetingConfig> {
        self.get(&format!("/api/v1/m/{code}")).await
    }

    pub async fn join(&self, code: &str, name: &str, passcode: &str) -> ApiResult<Entry> {
        self.post(&format!("/api/m/{code}/join"), &json!({"name": name, "pwd": passcode, "e2ee": 1})).await
    }

    pub async fn lobby(&self, code: &str) -> ApiResult<Entry> {
        self.get(&format!("/api/m/{code}/lobby")).await
    }

    pub async fn fresh_token(&self, code: &str) -> ApiResult<Entry> {
        self.get(&format!("/api/m/{code}/token")).await
    }

    /// I started or stopped recording on this computer (recordings.py):
    /// everyone sees it. Refused when the host hasn't let me record.
    pub async fn recording(&self, code: &str, on: bool) -> ApiResult<()> {
        self.post_value(&format!("/api/m/{code}/recording"), &json!({"on": on})).await.map(|_| ())
    }

    pub async fn presence(&self, code: &str, here: bool) -> ApiResult<()> {
        self.post_value(&format!("/api/m/{code}/presence"), &json!({"here": here})).await.map(|_| ())
    }

    /// One of the meeting's actions (control.py): hand, rename, mute, admit...
    pub async fn act(&self, code: &str, action: &str, mut data: Value) -> ApiResult<Value> {
        data["action"] = json!(action);
        self.post_value(&format!("/api/m/{code}/do"), &data).await
    }

    pub async fn waiting(&self, code: &str) -> ApiResult<Vec<Waiting>> {
        let body = self.act(code, "waiting", json!({})).await?;
        serde_json::from_value(body["waiting"].clone()).map_err(|_| ApiError::NotRoom)
    }

    pub async fn chat_history(&self, code: &str) -> ApiResult<Vec<ChatMessage>> {
        Ok(self.get::<ChatHistory>(&format!("/api/m/{code}/chat")).await?.messages)
    }

    /// Sends `body` to `to` ("everyone", "hosts" or someone's identity),
    /// as a reply to message `reply_to` when there is one.
    pub async fn send_chat(&self, code: &str, to: &str, body: &str, reply_to: Option<i64>) -> ApiResult<ChatMessage> {
        let data = json!({"to": to, "body": body, "replyTo": reply_to});
        let answer = self.post_value(&format!("/api/m/{code}/chat"), &data).await?;
        serde_json::from_value(answer["message"].clone()).map_err(|_| ApiError::NotRoom)
    }

    /// Sends a sealed file to `to` (e2ee.rs seal_file), with `body`, the
    /// sealed message that carries its name, type, size and key.
    pub async fn send_chat_file(&self, code: &str, to: &str, body: &str, sealed: Vec<u8>) -> ApiResult<ChatMessage> {
        if self.csrf.lock().is_empty() {
            self.hello().await?;
        }
        let part = reqwest::multipart::Part::bytes(sealed)
            .file_name("sealed")
            .mime_str("application/octet-stream")
            .map_err(|_| ApiError::Refused("That file can't be sent.".into(), 0))?;
        let form =
            reqwest::multipart::Form::new().text("to", to.to_owned()).text("body", body.to_owned()).part("file", part);
        let token = self.csrf.lock().clone();
        let path = format!("/api/m/{code}/chat/file");
        let answer = self.send(self.http.post(self.absolute(&path)).header("X-CSRF", token).multipart(form)).await?;
        serde_json::from_value(answer["message"].clone()).map_err(|_| ApiError::NotRoom)
    }

    /// Puts my `emoji` on a message, or takes it off when it is there.
    pub async fn react_chat(&self, code: &str, id: i64, emoji: &str) -> ApiResult<Value> {
        self.post_value(&format!("/api/m/{code}/chat/{id}/react"), &json!({"emoji": emoji})).await
    }

    /// Deletes a message: my own, or anyone's for a host.
    pub async fn delete_chat(&self, code: &str, id: i64) -> ApiResult<Value> {
        self.post_value(&format!("/api/m/{code}/chat/{id}/delete"), &json!({})).await
    }
}

#[cfg(test)]
mod tests {
    use super::{Server, origin};
    use crate::cookies::Jar;

    #[test]
    fn an_address_becomes_an_origin() {
        assert_eq!(origin("room.example.com").as_deref(), Some("https://room.example.com"));
        assert_eq!(origin("http://10.0.1.14:8104/j/123?pwd=x").as_deref(), Some("http://10.0.1.14:8104"));
        assert_eq!(origin("https://room.example.com/").as_deref(), Some("https://room.example.com"));
        assert_eq!(origin("  "), None);
        assert_eq!(origin("ftp://x"), None);
    }

    #[test]
    fn a_meeting_is_an_id_or_a_link() {
        use super::parse_meeting;
        assert_eq!(parse_meeting("400 000 0001"), Some((None, "4000000001".into(), String::new())));
        let link = parse_meeting("https://room.example.com/j/4000000001?pwd=Abc1").unwrap();
        assert_eq!(link, (Some("https://room.example.com".into()), "4000000001".into(), "Abc1".into()));
        assert_eq!(parse_meeting("hello"), None);
    }

    #[test]
    fn signaling_follows_the_web_app() {
        let tls = Server::new("https://room.example.com", Jar::default());
        assert_eq!(tls.signal_url(7880), "wss://room.example.com");
        let plain = Server::new("http://10.0.1.14:8104", Jar::default());
        assert_eq!(plain.signal_url(7880), "ws://10.0.1.14:7880");
    }
}
