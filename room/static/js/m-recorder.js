/* Recording in this browser, saved on this computer: meetings are end-to-end
 * encrypted, so a recording never goes to the server. The picture from
 * m-rec-canvas.js and the sound from m-rec-audio.js go into a
 * MediaRecorder; where the browser can write files (Chrome, Edge) the
 * person picks the file first and each five seconds is written to it as it
 * comes, so nothing waits in memory; elsewhere the recording is kept in
 * memory and downloaded when it stops. Everyone sees that the meeting is
 * being recorded: the server is told when it starts and stops. */
import { M, on, url, post, state, displayName, participant } from "./m-core.js";
import { banner, confirmBox } from "./m-ui.js";
import { startCanvas, stopCanvas } from "./m-rec-canvas.js";
import { startMix, stopMix } from "./m-rec-audio.js";
import { saveBlob } from "./dom.js";
import { toast, toastError } from "./toast.js";

var TYPES = ["video/webm;codecs=vp9,opus", "video/webm;codecs=vp8,opus", "video/webm", "video/mp4"];
var FPS = 25;
var btn = document.getElementById("btn-record");
var rec = null;   // {recorder, mime, name, file, chain, kept, failed}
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

function fileName(mime) {
  var d = new Date();
  var pad = function (n) { return String(n).padStart(2, "0"); };
  var when = d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate()) + " " + pad(d.getHours()) + pad(d.getMinutes());
  // Only what every system takes in a file name.
  var topic = (M.cfg.topic || "Meeting").replace(/[^\w .,()&-]/g, "").trim().slice(0, 60) || "Meeting";
  return topic + " " + when + (mime.indexOf("mp4") !== -1 ? ".mp4" : ".webm");
}

// Where the browser lets a page write a file: the file the person picks.
function pickFile(name, mime) {
  if (!window.showSaveFilePicker) return Promise.resolve(null);
  var ext = name.slice(name.lastIndexOf("."));
  return window.showSaveFilePicker({ suggestedName: name, types: [{ description: "Video", accept: { [mime.split(";")[0]]: [ext] } }] })
    .then(function (handle) { return handle.createWritable(); });
}

function begin(mime, name, file) {
  var stream = new MediaStream([startCanvas(FPS), startMix()]);
  var recorder = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 2500000, audioBitsPerSecond: 128000 });
  var r = { recorder: recorder, mime: mime, name: name, file: file, chain: Promise.resolve(), kept: [], failed: false };
  recorder.ondataavailable = function (e) {
    if (!e.data || !e.data.size) return;
    if (!r.file) { r.kept.push(e.data); return; }
    r.chain = r.chain.then(function () { return r.file.write(e.data); }).catch(function () { r.failed = true; });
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
  var name = fileName(mime);
  return pickFile(name, mime).then(function (file) {
    return post("recording", { on: true }).then(function () {
      begin(mime, name, file);
      toast("Recording to this computer");
    }, function (err) { if (file) file.abort(); throw err; });
  }).catch(function (err) { if (err && err.name !== "AbortError") toastError(err); });
}

// Stop, wait for the last piece, then close the file or download it.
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
    post("recording", { on: false }).catch(function () {});
    if (!r.file) return saveBlob(new Blob(r.kept, { type: r.mime.split(";")[0] }), r.name);
    return r.chain.then(function () { return r.file.close(); });
  }).then(function () {
    toast(r.failed ? "Part of the recording couldn't be written to the file." : "Recording saved on this computer",
      null, null, r.failed);
  });
}

on("record-toggle", function () {
  if (!M.room) return;
  if (!rec) { startRecording(); return; }
  confirmBox("Stop recording?", "The recording is saved on this computer.", "Stop recording")
    .then(function (yes) { if (yes) stopRecording(); });
});

// Leaving while recording: finish what can be finished.
on("gone", function () { if (rec) stopRecording(); });
window.addEventListener("pagehide", function () {
  if (!rec) return;
  var form = new FormData();
  form.append("_csrf", csrf());
  navigator.sendBeacon(url("recording"), form);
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
