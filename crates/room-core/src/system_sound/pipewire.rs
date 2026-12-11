//! Through PipeWire: a recording node of Room's own (`pw-record`, linked
//! to nothing by itself), and every other app's audio output linked to it
//! (`pw-link`), left to left and right to right, PipeWire mixing them. The
//! apps are found in `pw-dump` every second and a half; a link goes by
//! itself when its app stops playing.

use std::collections::HashSet;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use livekit::webrtc::audio_source::native::NativeAudioSource;
use serde_json::Value;

const NODE: &str = "room-shared-sound";

pub fn available() -> bool {
    dump().is_some() && Command::new("pw-record").arg("--version").output().is_ok()
}

fn dump() -> Option<Vec<Value>> {
    let out = Command::new("pw-dump").stderr(Stdio::null()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

fn props(o: &Value) -> &Value {
    &o["info"]["props"]
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// Which side a channel goes to: left, right, or (mono, centre) both.
fn sides(channel: &str) -> &'static [&'static str] {
    match channel {
        "LFE" => &[],
        c if c.ends_with('L') => &["FL"],
        c if c.ends_with('R') => &["FR"],
        _ => &["FL", "FR"],
    }
}

/// The links wanted now: each other app's output port to my node's input
/// port on its side, as (output port, input port).
pub fn wanted(objects: &[Value], own_pid: u64) -> Vec<(u64, u64)> {
    let node_of = |name: &str| -> Vec<u64> {
        objects
            .iter()
            .filter(|o| o["type"] == "PipeWire:Interface:Node" && props(o)["node.name"] == name)
            .filter_map(|o| number(&o["id"]))
            .collect()
    };
    let mine = node_of(NODE);
    // A node's process is on it, or on the client that made it.
    let pid_of = |node: &Value| {
        number(&props(node)["application.process.id"]).or_else(|| {
            let client = number(&props(node)["client.id"])?;
            let c = objects
                .iter()
                .find(|o| o["type"] == "PipeWire:Interface:Client" && number(&o["id"]) == Some(client))?;
            number(&props(c)["application.process.id"])
        })
    };
    let apps: Vec<u64> = objects
        .iter()
        .filter(|o| o["type"] == "PipeWire:Interface:Node" && props(o)["media.class"] == "Stream/Output/Audio")
        .filter(|o| pid_of(o) != Some(own_pid))
        .filter_map(|o| number(&o["id"]))
        .collect();
    let ports = |nodes: &[u64], direction: &str| -> Vec<(u64, String)> {
        objects
            .iter()
            .filter(|o| o["type"] == "PipeWire:Interface:Port" && o["info"]["direction"] == direction)
            .filter(|o| number(&props(o)["node.id"]).is_some_and(|n| nodes.contains(&n)))
            .filter_map(|o| Some((number(&o["id"])?, props(o)["audio.channel"].as_str().unwrap_or("MONO").to_owned())))
            .collect()
    };
    let inputs = ports(&mine, "input");
    let mut links = Vec::new();
    for (out, channel) in ports(&apps, "output") {
        for side in sides(&channel) {
            links.extend(inputs.iter().filter(|(_, c)| c == side).map(|(id, _)| (out, *id)));
        }
    }
    links
}

pub fn start(source: NativeAudioSource, stop: Arc<AtomicBool>) -> Result<(), String> {
    let mut child = Command::new("pw-record")
        .args(["--target", "0", "--raw", "--rate", "48000", "--channels", "2", "--format", "s16", "--latency", "20ms"])
        .args(["-P", &format!("{{ node.name = \"{NODE}\" node.description = \"Room shared sound\" }}"), "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let out = child.stdout.take().ok_or("No sound came from PipeWire.")?;
    let st = stop.clone();
    std::thread::Builder::new()
        .name("room-sound-out".into())
        .spawn(move || super::send(out, &source, &st))
        .map_err(|e| e.to_string())?;
    std::thread::Builder::new()
        .name("room-sound-links".into())
        .spawn(move || follow(child, stop))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Links the apps as they come, until stopped; then the node goes.
fn follow(mut child: Child, stop: Arc<AtomicBool>) {
    let me = std::process::id() as u64;
    let mut linked: HashSet<(u64, u64)> = HashSet::new();
    while !stop.load(Ordering::Relaxed) && child.try_wait().ok().flatten().is_none() {
        let want = dump().map(|d| wanted(&d, me)).unwrap_or_default();
        linked.retain(|l| want.contains(l));
        for (out, input) in want {
            if linked.insert((out, input)) {
                let _ =
                    Command::new("pw-link").args([out.to_string(), input.to_string()]).stderr(Stdio::null()).output();
            }
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: u64, class: &str, name: &str, pid: u64) -> Value {
        json!({"id": id, "type": "PipeWire:Interface:Node", "info": {"props": {"media.class": class, "node.name": name, "application.process.id": pid}}})
    }

    fn port(id: u64, node: u64, direction: &str, channel: &str) -> Value {
        json!({"id": id, "type": "PipeWire:Interface:Port", "info": {"direction": direction, "props": {"node.id": node, "audio.channel": channel}}})
    }

    #[test]
    fn links_others_but_not_me() {
        let objects = vec![
            node(10, "Stream/Input/Audio", NODE, 5),
            port(11, 10, "input", "FL"),
            port(12, 10, "input", "FR"),
            node(20, "Stream/Output/Audio", "firefox", 900),
            port(21, 20, "output", "FL"),
            port(22, 20, "output", "FR"),
            json!({"id": 30, "type": "PipeWire:Interface:Node", "info": {"props": {"media.class": "Stream/Output/Audio", "client.id": 7}}}),
            json!({"id": 7, "type": "PipeWire:Interface:Client", "info": {"props": {"application.process.id": "123"}}}),
            port(31, 30, "output", "FL"),
            node(40, "Stream/Output/Audio", "mono", 901),
            port(41, 40, "output", "MONO"),
        ];
        let mut links = wanted(&objects, 123);
        links.sort();
        assert_eq!(links, vec![(21, 11), (22, 12), (41, 11), (41, 12)]);
    }
}
