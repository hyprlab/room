//! End-to-end encryption, as the browser does it (m-crypto.js, m-e2ee.js,
//! m-seal.js), byte for byte, so the app and browsers read each other: a
//! P-256 key pair a meeting, a media key of my own that LiveKit encrypts my
//! audio, video and data with, sealed for each other person with a key only
//! the two of us can work out (ECDH, then HKDF-SHA-256 and AES-256-GCM) and
//! passed through the server, which can't open it. When someone leaves I
//! make a new media key. Chat is sealed with a key made from the sender's
//! media key, or privately with the key two people share. docs/SECURITY.md
//! has the design.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use aws_lc_rs::agreement::{self, ECDH_P256, PrivateKey, UnparsedPublicKey};
use aws_lc_rs::{digest, hkdf, rand};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use livekit::e2ee::key_provider::{KeyProvider, KeyProviderOptions};
use livekit::e2ee::{E2eeOptions, EncryptionType};
use livekit::prelude::*;
use parking_lot::Mutex;
use serde_json::{Value, json};

use crate::api::Server;

const SALT: &[u8] = b"Room E2EE v1";
const RING: i32 = 16;
/// How long others get to hear of my new key before I send with it.
const SWITCH: Duration = Duration::from_secs(1);
const VERSION: &str = "e2ee1";

pub fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn unb64(text: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(text).ok()
}

fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    rand::fill(&mut out).expect("the system's random numbers");
    out
}

struct Len(usize);

impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

/// An AES-256-GCM key from secret bytes, for one purpose ("wrap", "chat").
pub fn derive(secret: &[u8], info: &str) -> LessSafeKey {
    let mut bytes = [0u8; 32];
    let info = [info.as_bytes()];
    hkdf::Salt::new(hkdf::HKDF_SHA256, SALT)
        .extract(secret)
        .expand(&info, Len(32))
        .and_then(|okm| okm.fill(&mut bytes))
        .expect("32 bytes from HKDF");
    aes_key(&bytes)
}

fn aes_key(raw: &[u8]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, raw).expect("a 32-byte key"))
}

/// A fresh 12-byte nonce, then the ciphertext and its tag.
pub fn seal(key: &LessSafeKey, data: &[u8], aad: &str) -> Vec<u8> {
    let iv: [u8; NONCE_LEN] = random();
    let mut out = data.to_vec();
    key.seal_in_place_append_tag(Nonce::assume_unique_for_key(iv), Aad::from(aad.as_bytes()), &mut out)
        .expect("AES-GCM seals");
    [iv.as_slice(), &out].concat()
}

pub fn open(key: &LessSafeKey, sealed: &[u8], aad: &str) -> Option<Vec<u8>> {
    if sealed.len() < NONCE_LEN {
        return None;
    }
    let (iv, rest) = sealed.split_at(NONCE_LEN);
    let nonce = Nonce::try_assume_unique_for_key(iv).ok()?;
    let mut buf = rest.to_vec();
    let plain = key.open_in_place(nonce, Aad::from(aad.as_bytes()), &mut buf).ok()?;
    Some(plain.to_vec())
}

/// A file sealed with a key of its own, as the web app's m-seal.js does it:
/// the bytes to upload, and the key the message carries (its "k").
pub fn seal_file(data: &[u8]) -> (Vec<u8>, String) {
    let raw: [u8; 32] = random();
    (seal(&aes_key(&raw), data, "file"), b64(&raw))
}

/// A sealed file's bytes, with the key its message carried.
pub fn open_file(sealed: &[u8], key: &str) -> Option<Vec<u8>> {
    let raw = unb64(key).filter(|k| k.len() == 32)?;
    open(&aes_key(&raw), sealed, "file")
}

/// The code everyone compares: four groups of five digits from SHA-256 of
/// each person's identity and public key, a line each, sorted.
pub fn security_code(people: &[(String, String)]) -> String {
    let mut lines: Vec<String> = people.iter().map(|(id, key)| format!("{id} {key}")).collect();
    lines.sort();
    let hash = digest::digest(&digest::SHA256, lines.join("\n").as_bytes());
    hash.as_ref()[..16]
        .chunks(4)
        .map(|c| format!("{:05}", u32::from_be_bytes([c[0], c[1], c[2], c[3]]) % 100_000))
        .collect::<Vec<_>>()
        .join(" ")
}

/// My key pair: the public half shown to everyone, the private half kept.
pub struct Pair {
    private: PrivateKey,
    public: String,
}

impl Pair {
    pub fn new() -> Self {
        let private = PrivateKey::generate(&ECDH_P256).expect("a P-256 key");
        let public = b64(private.compute_public_key().expect("its public half").as_ref());
        Pair { private, public }
    }

    /// The 32 bytes only my pair and theirs can work out.
    pub fn shared(&self, theirs: &str) -> Option<[u8; 32]> {
        let peer = UnparsedPublicKey::new(&ECDH_P256, unb64(theirs)?);
        agreement::agree(&self.private, peer, (), |s| s.try_into().map_err(|_| ())).ok()
    }

    fn key_with(&self, theirs: &str, info: &str) -> Option<LessSafeKey> {
        Some(derive(&self.shared(theirs)?, info))
    }
}

impl Default for Pair {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Default)]
struct State {
    me: String,
    n: i32,
    raw: [u8; 32],
    old: HashMap<i32, [u8; 32]>,
    /// Everyone else's public key, and media keys by index.
    pubs: HashMap<String, String>,
    keys: HashMap<String, HashMap<i32, [u8; 32]>>,
    /// Whom I last sealed which key for: "pub:index".
    handed: HashMap<String, String>,
}

/// A meeting's keys, and the passing of them through the server.
pub struct Keys {
    pair: Pair,
    provider: KeyProvider,
    state: Mutex<State>,
    server: Arc<Server>,
    code: String,
}

impl Keys {
    pub fn new(server: Arc<Server>, code: String) -> Arc<Self> {
        // No ratcheting: each key is set, never derived from a failure.
        let options = KeyProviderOptions { ratchet_window_size: 0, failure_tolerance: -1, ..Default::default() };
        let state = State { raw: random(), ..State::default() };
        Arc::new(Keys {
            pair: Pair::new(),
            provider: KeyProvider::new(options),
            state: Mutex::new(state),
            server,
            code,
        })
    }

    /// What a room needs to encrypt media and data with these keys.
    pub fn options(&self) -> E2eeOptions {
        E2eeOptions { encryption_type: EncryptionType::Gcm, key_provider: self.provider.clone() }
    }

    pub fn public(&self) -> &str {
        &self.pair.public
    }

    /// In the room: my key for my own media, my public key shown to all,
    /// and my key sealed for whoever is here.
    pub fn start(self: &Arc<Self>, room: &Room) {
        let me = room.local_participant().identity();
        {
            let mut st = self.state.lock();
            st.me = me.to_string();
            st.handed.clear();
            self.provider.set_key(&me, st.n, st.raw.to_vec());
        }
        let (keys, room_people) = (self.clone(), people(room));
        crate::rt::spawn(async move {
            let _ =
                keys.server.post_value(&format!("/api/m/{}/e2ee", keys.code), &json!({"pub": keys.pair.public})).await;
            keys.offer(&room_people);
        });
    }

    /// Seals my current key for each of `who` (identity, public key) I
    /// haven't sealed it for, and sends them on.
    pub fn offer(self: &Arc<Self>, who: &[(String, String)]) {
        let (n, items) = {
            let mut st = self.state.lock();
            let (n, raw, me) = (st.n, st.raw, st.me.clone());
            let mut items = Vec::new();
            for (to, key) in who {
                let tag = format!("{key}:{n}");
                if *to == me || key.is_empty() || st.handed.get(to) == Some(&tag) {
                    continue;
                }
                st.pubs.insert(to.clone(), key.clone());
                st.handed.insert(to.clone(), tag);
                if let Some(wrap) = self.pair.key_with(key, "wrap") {
                    items.push(json!({"to": to, "key": b64(&seal(&wrap, &raw, &format!("{me}|{to}|{n}")))}));
                }
            }
            (n, items)
        };
        if items.is_empty() {
            return;
        }
        let body = json!({"n": n, "pub": self.pair.public, "keys": items});
        let keys = self.clone();
        crate::rt::spawn(async move {
            let _ = keys.server.post_value(&format!("/api/m/{}/e2ee/keys", keys.code), &body).await;
        });
    }

    /// A sealed key from someone: opened and given to LiveKit. True when it
    /// opened, so messages it seals can be read now.
    pub fn received(&self, msg: &Value) -> bool {
        let field = |k: &str| msg.get(k).and_then(Value::as_str).unwrap_or_default();
        let (from, key, sealed) = (field("from"), field("pub"), field("key"));
        let Some(n) = msg.get("n").and_then(Value::as_i64).map(|n| n as i32).filter(|n| (0..RING).contains(n)) else {
            return false;
        };
        let mut st = self.state.lock();
        if st.pubs.get(from).is_some_and(|shown| shown != key) {
            return false;
        }
        let aad = format!("{from}|{}|{n}", st.me);
        let opened = self.pair.key_with(key, "wrap").and_then(|wrap| open(&wrap, &unb64(sealed)?, &aad));
        let Some(raw) = opened.and_then(|r| <[u8; 32]>::try_from(r).ok()) else { return false };
        st.pubs.insert(from.to_owned(), key.to_owned());
        st.keys.entry(from.to_owned()).or_default().insert(n, raw);
        self.provider.set_key(&from.to_owned().into(), n, raw.to_vec());
        // LiveKit seals my data messages with the key index set last, for
        // anyone: set mine again so it stays mine.
        self.provider.set_key(&st.me.clone().into(), st.n, st.raw.to_vec());
        true
    }

    /// Someone left: a new key of my own, sealed for everyone still here,
    /// used once they have had a moment to take it.
    pub fn rotate(self: &Arc<Self>, left: &str, room: &Room) {
        let (n, raw) = {
            let mut st = self.state.lock();
            st.keys.remove(left);
            let (old_n, old_raw) = (st.n, st.raw);
            st.old.insert(old_n, old_raw);
            st.n = (st.n + 1) % RING;
            st.raw = random();
            st.handed.clear();
            (st.n, st.raw)
        };
        self.offer(&people(room));
        let keys = self.clone();
        let local = room.local_participant().identity();
        let manager = room.e2ee_manager().clone();
        crate::rt::spawn(async move {
            tokio::time::sleep(SWITCH).await;
            if keys.state.lock().n == n {
                keys.provider.set_key(&local, n, raw.to_vec());
                use_index(&manager, &local, n);
            }
        });
    }

    /// A track I just published sends with my current key.
    pub fn published(&self, room: &Room) {
        let n = self.state.lock().n;
        use_index(room.e2ee_manager(), &room.local_participant().identity(), n);
    }

    /// The code for everyone in `room`, or None while a key is missing.
    pub fn code(&self, room: &Room) -> Option<String> {
        let mut all = people(room);
        all.push((room.local_participant().identity().to_string(), self.pair.public.clone()));
        all.iter().all(|(_, key)| !key.is_empty()).then(|| security_code(&all))
    }

    fn chat_key(&self, kind: &str, from: &str, to: &str, n: i32) -> Option<LessSafeKey> {
        let st = self.state.lock();
        if kind == "p" {
            let other = if from == st.me { to } else { from };
            return self.pair.key_with(st.pubs.get(other)?, "chat");
        }
        let raw = if from == st.me {
            if n == st.n { Some(st.raw) } else { st.old.get(&n).copied() }
        } else {
            st.keys.get(from)?.get(&n).copied()
        };
        Some(derive(&raw?, "chat"))
    }

    /// A message's content ({"t": text}) sealed for `to`: "everyone",
    /// "hosts", or someone's identity (privately).
    pub fn seal_message(&self, to: &str, content: &Value) -> Option<String> {
        let (me, n) = {
            let st = self.state.lock();
            (st.me.clone(), st.n)
        };
        let private = to != "everyone" && to != "hosts";
        let (kind, n) = if private { ("p", 0) } else { ("s", n) };
        let key = self.chat_key(kind, &me, to, n)?;
        let sealed = seal(&key, content.to_string().as_bytes(), &format!("{me}|{to}"));
        let (iv, ct) = sealed.split_at(NONCE_LEN);
        Some(format!("{VERSION}.{kind}.{n}.{}.{}", b64(iv), b64(ct)))
    }

    /// A message's content, or None while its key hasn't come (or never
    /// will: it was sent before I joined).
    pub fn open_message(&self, from: &str, to: &str, body: &str) -> Option<Value> {
        let parts: Vec<&str> = body.split('.').collect();
        let [VERSION, kind, n, iv, ct] = parts[..] else { return None };
        let key = self.chat_key(kind, from, to, n.parse().ok()?)?;
        let sealed = [unb64(iv)?, unb64(ct)?].concat();
        serde_json::from_slice(&open(&key, &sealed, &format!("{from}|{to}"))?).ok()
    }
}

/// Everyone else in the room, with the public key they show.
fn people(room: &Room) -> Vec<(String, String)> {
    room.remote_participants()
        .values()
        .map(|p| (p.identity().to_string(), p.attributes().get("e2ee").cloned().unwrap_or_default()))
        .collect()
}

/// My own tracks send with key `n`: LiveKit starts a new one at 0.
fn use_index(manager: &livekit::e2ee::manager::E2eeManager, me: &ParticipantIdentity, n: i32) {
    for ((who, _), cryptor) in manager.frame_cryptors() {
        if who == *me {
            cryptor.set_key_index(n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_opens_only_with_its_own_key() {
        let (sealed, key) = seal_file(b"a picture");
        assert_eq!(open_file(&sealed, &key).unwrap(), b"a picture");
        let (_, other) = seal_file(b"x");
        assert!(open_file(&sealed, &other).is_none());
        assert!(open_file(&sealed, "short").is_none());
    }

    #[test]
    fn two_pairs_work_out_the_same_secret_and_seal_for_each_other() {
        let (a, b) = (Pair::new(), Pair::new());
        let (ab, ba) = (a.shared(&b.public).unwrap(), b.shared(&a.public).unwrap());
        assert_eq!(ab, ba);
        let sealed = seal(&derive(&ab, "wrap"), b"media key", "a|b|0");
        assert_eq!(open(&derive(&ba, "wrap"), &sealed, "a|b|0").unwrap(), b"media key");
        assert!(open(&derive(&ba, "wrap"), &sealed, "a|b|1").is_none());
        assert!(open(&derive(&ba, "chat"), &sealed, "a|b|0").is_none());
    }

    #[test]
    fn the_security_code_is_the_same_whatever_the_order() {
        let one = vec![("b".to_owned(), "KB".to_owned()), ("a".to_owned(), "KA".to_owned())];
        let two = vec![("a".to_owned(), "KA".to_owned()), ("b".to_owned(), "KB".to_owned())];
        let code = security_code(&one);
        assert_eq!(code, security_code(&two));
        assert_eq!(code.len(), 23);
        assert_ne!(code, security_code(&[("a".to_owned(), "KX".to_owned()), ("b".to_owned(), "KB".to_owned())]));
    }
}
