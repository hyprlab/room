/* The settings dialog (audio, video, background, general) and the meeting
 * information dialog. Preferences apply as they change; the device lists,
 * the input meter and the camera preview run only while the dialog is open. */
import { createLocalVideoTrack } from "livekit-client";
import { M, on, el, copyText } from "./m-core.js";
import { onOpen } from "./dialogs.js";
import { pref, setPref, local } from "./m-prefs.js";
import { media, meter, switchDevice, publication, videoOptions } from "./m-media.js";
import { devices } from "./m-devices.js";
import { testTone } from "./m-sound.js";
import { code } from "./m-e2ee.js";
import { toast, toastError } from "./toast.js";

var $ = function (id) { return document.getElementById(id); };
var dialog = $("dlg-settings");
var stopMeter = function () {};
var previewTrack = null;
var KEYS = [["Alt+A", "Mute or unmute"], ["Alt+V", "Start or stop video"], ["Alt+S", "Share screen"],
  ["Alt+H", "Chat"], ["Alt+U", "Participants"], ["Alt+Y", "Raise or lower hand"], ["Alt+F", "Full screen"],
  ["Alt+R", "Record"], ["Alt+W", "Whiteboard"], ["Alt+C", "Captions"], ["Alt+Q", "Leave"], ["Space", "Hold to talk while muted"]];

function fillSelect(select, kind, key) {
  return devices(kind).then(function (list) {
    select.textContent = "";
    list.forEach(function (d, i) {
      var opt = el("option", "", d.label || kind + " " + (i + 1));
      opt.value = d.deviceId;
      select.appendChild(opt);
    });
    var chosen = (M.room && M.room.getActiveDevice(kind)) || local(key);
    if (chosen) select.value = chosen;
    select.disabled = !list.length;
  });
}

function micTrack() {
  var pub = publication("mic");
  return (pub && pub.track) || media.mic;
}

function cameraTrack() {
  var pub = publication("cam");
  if (pub && pub.track && !pub.isMuted) return Promise.resolve(pub.track);
  if (media.cam && media.camOn) return Promise.resolve(media.cam);
  return createLocalVideoTrack(videoOptions()).then(function (t) { previewTrack = t; return t; });
}

function showTab(name) {
  dialog.querySelectorAll(".mset-pane").forEach(function (p) { p.hidden = p.dataset.tab !== name; });
  if (name === "video" || name === "background") {
    cameraTrack().then(function (track) {
      var video = $(name === "video" ? "set-video" : "set-video-bg");
      track.attach(video);
      video.classList.toggle("is-mirrored", !!pref("mirror"));
    }).catch(function () {});
  }
}

function opened() {
  dialog.querySelectorAll("[data-pref]").forEach(function (input) {
    var value = pref(input.dataset.pref);
    if (input.type === "checkbox") input.checked = !!value;
    else input.value = String(value);
  });
  fillSelect($("set-mic"), "audioinput", "mic");
  fillSelect($("set-cam"), "videoinput", "cam");
  fillSelect($("set-speaker"), "audiooutput", "speaker");
  $("set-speaker").parentElement.hidden = !window.HTMLMediaElement.prototype.setSinkId;
  stopMeter();
  stopMeter = meter(micTrack(), function (v) { $("set-level").style.width = Math.round(v * 100) + "%"; });
  var tab = dialog.querySelector('input[name="mset-tab"]:checked');
  showTab(tab ? tab.value : "audio");
}

function closed() {
  stopMeter();
  stopMeter = function () {};
  if (previewTrack) { previewTrack.stop(); previewTrack = null; }
}

onOpen("dlg-settings", opened);
dialog.addEventListener("close", closed);
dialog.addEventListener("change", function (e) {
  var t = e.target;
  if (t.name === "mset-tab") { showTab(t.value); return; }
  if (t.dataset.pref) {
    var value = t.type === "checkbox" ? t.checked : /^\d+$/.test(t.value) ? parseInt(t.value, 10) : t.value;
    setPref(t.dataset.pref, value);
    if (/^(noise_suppression|echo_cancellation|auto_gain|hd)$/.test(t.dataset.pref)) {
      toast("Applies the next time the microphone or camera starts");
    }
  }
});
[["set-mic", "audioinput"], ["set-cam", "videoinput"], ["set-speaker", "audiooutput"]].forEach(function (pair) {
  $(pair[0]).addEventListener("change", function () {
    switchDevice(pair[1], $(pair[0]).value).then(function () { if (dialog.open) opened(); }).catch(toastError);
  });
});
$("set-test-speaker").addEventListener("click", function () { testTone(local("speaker")); });

var keys = $("keys-list");
KEYS.forEach(function (k) {
  var dt = el("dt");
  dt.appendChild(el("kbd", "", k[0]));
  keys.append(dt, el("dd", "", k[1]));
});

// ———— meeting information ————

function inviteLink() {
  var pwd = M.meta.passcode || new URLSearchParams(location.search).get("pwd") || "";
  return location.origin + "/j/" + M.cfg.code + (pwd ? "?pwd=" + encodeURIComponent(pwd) : "");
}

function invitation() {
  var lines = [(M.meta.host || "The host") + " is inviting you to a meeting.", "", "Topic: " + (M.meta.topic || M.cfg.topic), "",
    "Join from a browser, no account or app needed:", inviteLink(), "", "Meeting ID: " + M.cfg.pretty];
  if (M.meta.passcode) lines.push("Passcode: " + M.meta.passcode);
  return lines.join("\n");
}

function showCode() {
  code().then(function (text) { $("info-code").textContent = text || "Waiting for everyone's keys"; });
}

onOpen("dlg-info", function () {
  showCode();
  $("info-link").textContent = inviteLink();
  $("info-server").textContent = location.host;
  $("info-passcode").textContent = M.meta.passcode || (M.cfg.needsPasscode ? "Included in the link" : "Not needed");
  $("info-email").href = "mailto:?subject=" + encodeURIComponent("Invitation: " + (M.meta.topic || M.cfg.topic)) +
    "&body=" + encodeURIComponent(invitation());
});
// The invite link to the clipboard: from here, More and the stage's menu.
export function copyInvite() { return copyText(inviteLink()).then(function () { toast("Invite link copied"); }); }

$("info-copy-link").addEventListener("click", copyInvite);
$("info-copy-text").addEventListener("click", function () { copyText(invitation()).then(function () { toast("Invitation copied"); }); });

on("e2ee", function () { if ($("dlg-info").open) showCode(); });

on("prefs", function (key) {
  if (key === "mirror") document.querySelectorAll(".mset-preview video, #pj-video").forEach(function (v) {
    v.classList.toggle("is-mirrored", !!pref("mirror"));
  });
});
