//! What the app keeps between runs (room-core's accounts.rs), as a global
//! every view reads, saved after every change; and the account signed in.

use std::sync::Arc;

use gpui_kit::{App, Global};
use room_core::accounts::{Prefs, Saved};
use room_core::api::Server;
use room_core::models::Me;

pub struct Store(pub Saved);

impl Global for Store {}

pub fn saved(cx: &App) -> &Saved {
    &cx.global::<Store>().0
}

pub fn prefs(cx: &App) -> Prefs {
    saved(cx).prefs.clone()
}

/// Changes what is kept, and writes it down.
pub fn update(cx: &mut App, change: impl FnOnce(&mut Saved)) {
    let store = &mut cx.global_mut::<Store>().0;
    change(store);
    store.save();
}

/// Someone signed in to a server.
#[derive(Clone)]
pub struct Account {
    pub server: Arc<Server>,
    pub server_name: String,
    pub me: Me,
}

impl Account {
    /// Keeps the server and the email; with `signed_in`, the account's
    /// cookies too, which keep it signed in next time ("Keep me signed in").
    pub fn keep(&self, signed_in: bool, cx: &mut App) {
        let kept = room_core::accounts::SavedServer {
            url: self.server.url.clone(),
            name: self.server_name.clone(),
            email: self.me.email.clone(),
            display_name: self.me.name.clone(),
            jar: if signed_in { self.server.jar() } else { Default::default() },
        };
        update(cx, |s| s.keep(kept));
    }
}
