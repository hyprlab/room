/* Recording in this browser: the picture from m-rec-canvas.js and the sound
 * from m-rec-audio.js go into a MediaRecorder, and every five seconds the
 * new piece is uploaded, in order, so stopping or a lost connection loses at
 * most a few seconds. The server keeps it for the meeting's host. Everyone
 * sees that the meeting is being recorded. */
import { M, on, url, post, state, displayName, participant } from "./m-core.js";
import { banner, confirmBox } from "./m-ui.js";
import { startCanvas, stopCanvas } from "./m-rec-canvas.js";
import { startMix, stopMix } from "./m-rec-audio.js";
import { toast, toastError } from "./toast.js";

var TYPES = ["video/webm;codecs=vp9,opus", "video/webm;codecs=vp8,opus", "video/webm", "video/mp4"];
var FPS = 25;
var btn = document.getElementById("btn-record");
var rec = null;   // {recorder, id, started, chain, kept, failed}
var told = false;

function csrf() { return document.querySelector('meta[name="csrf"]').content; }

function supported() {
  if (!window.MediaRecorder) return "";
  return TYPES.filter(function (t) { return MediaRecorder.isTypeSupported(t); })[0] || "";
}

function label(on_) {
  btn.classList.toggle("is-active", on_);
  btn.querySelector(".tbtn-text").textContent = on_ ? "Stop recording" : "Record";
}

function send(r, blob) {
  var seconds = Math.round((Date.now() - r.started) / 1000);
  var attempt = function () {
    return fetch(url("recording/" + r.id + "/chunk?t=" + seconds), {
      method: "POST", body: blob, headers: { "X-CSRF": csrf(), "Content-Type": "application/octet-stream" }
    }).then(function (resp) { if (!resp.ok) throw new Error("upload refused"); });
  };
  r.chain = r.chain.then(attempt).catch(function () {
    return new Promise(function (ok) { setTimeout(ok, 1500); }).then(attempt);
  }).catch(function () { r.failed = true; });
}

function begin(mime, id) {
  var stream = new MediaStream([startCanvas(FPS), startMix()]);
  var recorder = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 2500000, audioBitsPerSecond: 128000 });
  var r = { recorder: recorder, id: id, mime: mime, started: Date.now(), chain: Promise.resolve(), kept: [], failed: false };
  recorder.ondataavailable = function (e) {
    if (!e.data || !e.data.size) return;
    if (!M.cfg.signedIn) r.kept.push(e.data);
    send(r, e.data);
  };
  recorder.start(5000);
  rec = r;
  label(true);
}

export function startRecording() {
  var mime = supported();
  if (!mime) {
    toast("This browser can't record. Try Chrome, Edge or Firefox.", null, null, true);
    return Promise.resolve();
  }
  return post("recording", { mime: mime.split(";")[0] }).then(function (r) {
    begin(mime, r.id);
    toast("Recording started");
  }).catch(toastError);
}

function saveLocally(r) {
  var a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob(r.kept, { type: r.mime.split(";")[0] }));
  a.download = "meeting-" + M.cfg.code + (r.mime.indexOf("mp4") !== -1 ? ".mp4" : ".webm");
  document.body.appendChild(a);
  a.click();
  a.remove();
}

function finished(r) {
  var where = M.cfg.signedIn ? "Saved to Recordings in your account" : "Saved for the meeting's host";
  if (r.failed) toast("Part of the recording didn't upload.", null, null, true);
  else if (M.cfg.signedIn) toast(where);
  if (!M.cfg.signedIn) toast(where, "Download a copy", function () { saveLocally(r); });
}

// Stop, wait for the last piece, upload it, then tell the server.
export function stopRecording() {
  var r = rec;
  if (!r) return Promise.resolve();
  rec = null;
  label(false);
  return new Promise(function (done) {
    r.recorder.onstop = done;
    try { r.recorder.stop(); } catch (_) { done(); }
  }).then(function () {
    stopCanvas();
    stopMix();
    return r.chain;
  }).then(function () {
    return post("recording/" + r.id + "/stop").catch(function () {});
  }).then(function () { finished(r); });
}

on("record-toggle", function () {
  if (!M.room) return;
  if (!rec) { startRecording(); return; }
  confirmBox("Stop recording?", "The recording is kept for the meeting's host.", "Stop recording")
    .then(function (yes) { if (yes) stopRecording(); });
});

// Leaving while recording: finish what can be finished.
on("gone", function () { if (rec) stopRecording(); });
window.addEventListener("pagehide", function () {
  if (!rec) return;
  var form = new FormData();
  form.append("_csrf", csrf());
  navigator.sendBeacon(url("recording/" + rec.id + "/stop"), form);
});

// Everyone else hears about a recording once.
on("meta", function () {
  var who = Object.keys(state("recording") || {}).filter(function (id) { return id !== M.me; });
  if (!who.length) { told = false; return; }
  if (told) return;
  told = true;
  var p = participant(who[0]);
  banner("This meeting is being recorded" + (p ? " by " + displayName(p) : "") + ".", [], 8000);
});
on("connected", function () { told = false; label(!!rec); });
