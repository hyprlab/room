/* The toolbar: microphone, camera, sharing, the panels, recording,
 * reactions and More, each kept in step with what I'm doing and what the
 * host allows. Keyboard shortcuts are here too. */
import { Track } from "livekit-client";
import { M, on, emit, state, isHost, everyone } from "./m-core.js";
import { isOn, setMic, setCam, setScreen, canShare } from "./m-media.js";
import { togglePanel, confirmBox } from "./m-ui.js";
import { toast, toastError } from "./toast.js";

var $ = function (id) { return document.getElementById(id); };
var micBtn = $("btn-mic"), camBtn = $("btn-cam"), shareBtn = $("btn-share");

// LiveKit reports the sources I may publish as protocol numbers.
var SOURCE_NUMBER = { camera: 1, microphone: 2, screen_share: 3, screen_share_audio: 4 };

export function allowed(source) {
  var rights = M.room && M.room.localParticipant.permissions;
  if (!rights) return true;
  var list = rights.canPublishSources || [];
  if (!rights.canPublish) return false;
  return !list.length || list.indexOf(SOURCE_NUMBER[source]) !== -1 || list.indexOf(source) !== -1;
}

function label(btn, text) { btn.querySelector(".tbtn-text").textContent = text; }

export function syncButtons() {
  var mic = isOn("mic"), cam = isOn("cam"), screen = isOn("screen");
  micBtn.classList.toggle("is-off", !mic);
  label(micBtn, mic ? "Mute" : "Unmute");
  camBtn.classList.toggle("is-off", !cam);
  label(camBtn, cam ? "Stop video" : "Start video");
  shareBtn.classList.toggle("is-active", screen);
  label(shareBtn, screen ? "Stop share" : "Share");
  shareBtn.parentElement.hidden = !canShare();
  document.getElementById("mtg").classList.toggle("is-host", isHost());
}

// The numbers on the toolbar: people in the meeting, unread chat.
export function badge(btn, value, isCount) {
  var b = btn.querySelector(".tbtn-badge");
  b.hidden = !value;
  b.textContent = value > 99 ? "99+" : String(value || "");
  b.classList.toggle("is-count", !!isCount);
}

export function toggleMic() {
  var on_ = !isOn("mic");
  if (on_ && !allowed(Track.Source.Microphone)) {
    toast("The host has muted you. Raise your hand to ask to speak.", null, null, true);
    return Promise.resolve();
  }
  return setMic(on_).catch(toastError);
}

export function toggleCam() {
  var on_ = !isOn("cam");
  if (on_ && !allowed(Track.Source.Camera)) {
    toast("The host has turned off participants' video.", null, null, true);
    return Promise.resolve();
  }
  return setCam(on_).catch(toastError);
}

function someoneElseSharing() {
  return everyone().filter(function (p) {
    return p.identity !== M.me && p.getTrackPublication(Track.Source.ScreenShare);
  })[0];
}

export function toggleShare(withAudio) {
  if (isOn("screen")) return setScreen(false).catch(toastError);
  if (!allowed(Track.Source.ScreenShare)) {
    toast("Only the host can share in this meeting.", null, null, true);
    return Promise.resolve();
  }
  var other = someoneElseSharing();
  var ask = other && !state("multi_share")
    ? (isHost() ? confirmBox("Share your screen?", other.name + " is sharing. Your screen will show as well.", "Share")
      : Promise.reject(new Error(other.name + " is sharing. Only one person can share at a time.")))
    : Promise.resolve(true);
  return ask.then(function (yes) {
    if (yes) return setScreen(true, withAudio);
  }).catch(function (err) {
    if (err && err.name === "NotAllowedError") return;   // the picker was cancelled
    toastError(err);
  });
}

micBtn.addEventListener("click", toggleMic);
camBtn.addEventListener("click", toggleCam);
// In a theater, Share offers a video file as well as a screen.
shareBtn.addEventListener("click", function () {
  if (state("theater") && !isOn("screen")) emit("share-menu", shareBtn);
  else toggleShare(false);
});
$("btn-people").addEventListener("click", function () { togglePanel("people"); });
$("btn-chat").addEventListener("click", function () { togglePanel("chat"); });
$("btn-record").addEventListener("click", function () { emit("record-toggle"); });

// ———— keyboard ————

var KEYS = {
  a: toggleMic, v: toggleCam, s: function () { toggleShare(false); },
  h: function () { togglePanel("chat"); }, u: function () { togglePanel("people"); },
  y: function () { emit("hand-toggle"); }, f: function () { emit("fullscreen"); },
  r: function () { emit("record-toggle"); }, w: function () { emit("board-toggle"); },
  c: function () { emit("captions-toggle"); }, q: function () { emit("leave-ask"); }
};

function typing(e) {
  return /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName) || e.target.isContentEditable;
}

// Hold Space to talk while muted; let go to mute again.
var held = false;

function shortcut(e) {
  var key = e.code.replace("Key", "").toLowerCase();
  return e.altKey && !e.ctrlKey && !e.metaKey ? KEYS[key] : null;
}

function talkKey(e) {
  if (e.code !== "Space" || e.repeat || !M.prefs.push_to_talk) return false;
  return !isOn("mic") && !document.querySelector("dialog[open]");
}

document.addEventListener("keydown", function (e) {
  if (!M.room || typing(e)) return;
  var fn = shortcut(e);
  if (fn) {
    e.preventDefault();
    fn();
  } else if (talkKey(e)) {
    e.preventDefault();
    held = true;
    toggleMic();
  }
});
document.addEventListener("keyup", function (e) {
  if (e.code === "Space" && held) { held = false; if (isOn("mic")) toggleMic(); }
});

["media", "rights", "meta", "connected", "track"].forEach(function (name) { on(name, syncButtons); });
on("joined", function () { badge($("btn-people"), everyone().length, true); });
on("left", function () { badge($("btn-people"), everyone().length, true); });
on("connected", function () { badge($("btn-people"), everyone().length, true); });
