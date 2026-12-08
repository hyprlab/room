/* From the link to the meeting: the preview, the name, the join call, the
 * waiting room or waiting for the host, and the screen after leaving. A
 * guest who asked to skip the preview next time joins straight away. */
import { M, on, emit, post, fetchJson, initials } from "./m-core.js";
import { media, startPreview, previewCamera, previewMic, meter, stopAll } from "./m-media.js";
import { local, pref, setPref } from "./m-prefs.js";
import { join, leave, park } from "./m-room.js";
import { setBusy } from "./api.js";
import { formError } from "./dom.js";
import { supported } from "./m-e2ee.js";

var $ = function (id) { return document.getElementById(id); };
var screens = ["prejoin", "lobby", "mtg", "ended"];
var stopMeter = function () {};
var polling = 0;

export function show(name) {
  screens.forEach(function (s) { $(s).hidden = s !== name; });
}

function drawPreview() {
  var video = $("pj-video");
  if (media.cam && media.camOn) media.cam.attach(video);
  else video.srcObject = null;
  video.classList.toggle("is-mirrored", !!pref("mirror"));
  $("pj-avatar").hidden = !!(media.cam && media.camOn);
  $("pj-initials").textContent = initials($("pj-name").value || "?");
  $("pj-cam").classList.toggle("is-off", !media.camOn);
  $("pj-mic").classList.toggle("is-off", !media.micOn);
  $("pj-cam").setAttribute("aria-label", media.camOn ? "Stop video" : "Start video");
  $("pj-mic").setAttribute("aria-label", media.micOn ? "Mute microphone" : "Unmute microphone");
  $("pj-camnote").hidden = !media.problem;
  $("pj-camnote").textContent = media.problem;
  stopMeter();
  stopMeter = media.micOn ? meter(media.mic, function (v) { $("pj-level").style.width = Math.round(v * 100) + "%"; })
    : function () { $("pj-level").style.width = "0"; };
}

function params() { return new URLSearchParams(location.search); }

function errorText(message) { formError($("pj-error"), message); }

function admitted(info) {
  stopMeter();
  clearTimeout(polling);
  show("mtg");
  return join(info).catch(function (err) {
    show("prejoin");
    errorText("Could not connect to the meeting: " + (err.message || err) + ". Check the connection and try again.");
  });
}

function wait(answer) {
  show("lobby");
  var hostWait = answer.state === "wait_host";
  $("lobby-title").textContent = hostWait ? "Waiting for the host to start this meeting."
    : "Please wait, the host will let you in soon.";
  $("lobby-message").hidden = !answer.message;
  $("lobby-message").textContent = answer.message || "";
  polling = setTimeout(hostWait ? requestJoin : poll, 3000);
}

function poll() {
  fetchJson("lobby").then(handle, function () { polling = setTimeout(poll, 5000); });
}

function handle(answer) {
  if (answer.state === "in") return admitted(answer);
  if (answer.state === "waiting" || answer.state === "wait_host") return wait(answer);
  stopAll();
  ended(answer.state === "ended" ? "ended" : "denied");
}

function requestJoin() {
  var name = $("pj-name").value.trim();
  local("name", name);
  return post("join", { name: name, pwd: $("pj-pwd").value.trim(), e2ee: 1 }).then(handle);
}

function submit(e) {
  if (e) e.preventDefault();
  var btn = $("pj-join");
  if (!$("pj-name").value.trim()) { errorText("Enter your name to join."); $("pj-name").focus(); return; }
  if (!supported()) { errorText(unsupported()); return; }
  errorText(null);
  setBusy(btn, true);
  if (pref("always_preview") === $("pj-skip").checked) setPref("always_preview", !$("pj-skip").checked);
  requestJoin().catch(function (err) {
    show("prejoin");
    errorText(err.message);
    if (/passcode/i.test(err.message)) { $("pj-pwd-field").hidden = false; $("pj-pwd").focus(); }
  }).finally(function () { setBusy(btn, false); });
}

// Every meeting is end-to-end encrypted, which needs a secure page and a
// browser that can encrypt each frame.
function unsupported() {
  if (!window.isSecureContext) return "This meeting is end-to-end encrypted, which needs a secure connection. Open the link with https://.";
  return "This browser can't join end-to-end encrypted meetings. Use a current Chrome, Edge, Firefox or Safari, or the Room app.";
}

var ENDED = {
  left: ["You left the meeting.", ""],
  ended: ["The host has ended this meeting.", "Thanks for joining."],
  removed: ["The host removed you from this meeting.", ""],
  denied: ["The host didn't let you in.", "You can ask the host for a new invitation."],
  elsewhere: ["You joined from another window.", "This window is no longer in the meeting."],
  lost: ["The connection to the meeting was lost.", "Check your network, then rejoin."]
};

export function ended(why) {
  clearTimeout(polling);
  show("ended");
  var text = ENDED[why] || ENDED.lost;
  $("ended-title").textContent = text[0];
  $("ended-hint").textContent = text[1];
  $("ended-rejoin").hidden = why === "removed" || why === "denied";
  emit("ended", why);
}

export function startPrejoin() {
  var p = params();
  $("pj-name").value = M.cfg.name || local("name");
  $("pj-pwd").value = p.get("pwd") || "";
  $("pj-pwd-field").hidden = !M.cfg.needsPasscode || !!p.get("pwd");
  $("pj-skip").checked = !pref("always_preview");
  show("prejoin");
  on("media", drawPreview);
  $("pj-name").addEventListener("input", function () { $("pj-initials").textContent = initials($("pj-name").value); });
  $("pj-form").addEventListener("submit", submit);
  $("pj-cam").addEventListener("click", function () { previewCamera(!media.camOn); });
  $("pj-mic").addEventListener("click", function () { previewMic(!media.micOn); });
  $("lobby-leave").addEventListener("click", function () { stopAll(); ended("left"); });
  $("ended-rejoin").addEventListener("click", function () { location.reload(); });
  return startPreview().then(function () {
    drawPreview();
    if (!pref("always_preview") && $("pj-name").value && $("pj-pwd-field").hidden) submit();
    else $("pj-name").focus();
  });
}

on("gone", function (why) { stopAll(); ended(why); });
on("leave-now", function () { leave("left"); });
on("to-waiting", function () { park().then(function () { wait({ state: "waiting" }); }); });
