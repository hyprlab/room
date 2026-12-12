//! Room's desktop core, without UI: the server's API (`api`), the accounts
//! kept on this computer (`accounts`), a meeting's protocol as the server
//! and the browsers speak it (`protocol`), and the media (`call`, `camera`,
//! `screen`, and a theater's `film`), carried by LiveKit as in the web app
//! and encrypted end to end (`e2ee`).
//! docs/DESKTOP.md.

pub mod accounts;
pub mod api;
pub mod background;
pub mod call;
pub mod camera;
#[cfg(windows)]
mod camera_mf;
pub mod cookies;
pub mod e2ee;
pub mod film;
pub mod frames;
pub mod logfile;
pub mod models;
mod monitor;
pub mod protocol;
pub mod record;
pub mod rt;
pub mod screen;
pub mod sketch;
pub mod sound;
pub mod stats;
pub mod system_sound;
pub mod update;
