//! Signs in to a server and keeps the session where the app looks for it,
//! for headless tests: the app opens signed in.
//!
//!   XDG_CONFIG_HOME=/tmp/x cargo run --example sign-in -- URL EMAIL PASSWORD

use room_core::accounts::{Saved, SavedServer};
use room_core::api::Server;
use room_core::cookies::Jar;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [url, email, password] = &args[..3] else { panic!("usage: URL EMAIL PASSWORD") };
    room_core::rt::runtime().block_on(async {
        let server = Server::new(url, Jar::default());
        let hello = server.hello().await.expect("a Room server");
        let me = server.sign_in(email, password).await.expect("signed in");
        let mut saved = Saved::load();
        saved.keep(SavedServer {
            url: server.url.clone(),
            name: hello.name,
            email: me.email,
            display_name: me.name.clone(),
            jar: server.jar(),
        });
        saved.save();
        println!("signed in as {}", me.name);
    });
}
