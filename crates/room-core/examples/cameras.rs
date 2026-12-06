//! Lists this computer's cameras and reads the first for three seconds: a
//! check of the camera without a window or a meeting.
//!
//!   cargo run --example cameras

use std::time::Duration;

use room_core::camera;
use room_core::frames::Feed;

fn main() {
    let cameras = camera::list();
    for found in &cameras {
        println!("{} ({})", found.name, found.id);
    }
    if cameras.is_empty() {
        println!("No camera.");
        return;
    }
    let preview = Feed::new();
    let running = match camera::start(None, preview.clone(), false, true) {
        Ok(running) => running,
        Err(why) => {
            println!("Couldn't start it: {why}");
            return;
        }
    };
    std::thread::sleep(Duration::from_secs(3));
    let last = preview.take();
    let size = last.as_ref().map(|f| format!("{}x{}", f.width, f.height)).unwrap_or_default();
    // How light the last picture is, 0 to 255: near 0 is a covered lens.
    let light = last.map_or(0, |f| f.bgra.iter().map(|&b| u64::from(b)).sum::<u64>() / f.bgra.len().max(1) as u64);
    println!("{}: {} pictures in 3 seconds, the last shown at {size}, lightness {light}", running.id, preview.count());
}
