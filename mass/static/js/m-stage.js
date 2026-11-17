/* What happens around the stage: the top bar (timer, recording, lock,
 * breakout room name, reconnecting), the view menu, full screen, picture in
 * picture, who is speaking, and tiles going when people leave. */
import { M, on, emit, state, everyone, isHost } from "./m-core.js";
import { pref, setPref } from "./m-prefs.js";
import { dropTile, speaking, refresh } from "./m-tiles.js";
import { heard, featured } from "./m-order.js";
import { schedule, setView } from "./m-layout.js";
import { toastError } from "./toast.js";
import { joinSound, leaveSound } from "./m-sound.js";

var $ = function (id) { return document.getElementById(id); };
var mtg = $("mtg");
var timer = 0;
var lastFeatured = "";
var lastReorder = 0;

function tick() {
  var started = Date.parse(M.meta.started || "") || Date.now();
  var s = Math.max(0, Math.floor((Date.now() - started) / 1000));
  var h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60;
  var text = (h ? h + ":" + String(m).padStart(2, "0") : String(m).padStart(2, "0")) + ":" + String(s % 60).padStart(2, "0");
  $("mtg-timer").textContent = text;
}

function topBar() {
  var recording = state("recording") || {};
  $("mtg-rec").hidden = !Object.keys(recording).length;
  $("mtg-locked").hidden = !state("locked");
  var plan = state("breakouts");
  var room = plan && (plan.rooms || []).filter(function (r) { return r.room === M.roomName; })[0];
  $("mtg-room").hidden = !room;
  $("mtg-room").textContent = room ? room.name : "";
  $("mtg-topic").textContent = M.meta.topic || $("mtg-topic").textContent;
  mtg.classList.toggle("hide-names", !pref("show_names"));
}

on("connected", function () {
  M.view = window.matchMedia("(max-width: 760px)").matches ? "speaker" : M.view;
  clearInterval(timer);
  timer = setInterval(tick, 1000);
  tick();
  topBar();
  emit("view");
});
on("meta", function () {
  topBar();
  everyone().forEach(refresh);
});
on("prefs", topBar);
on("gone", function () { clearInterval(timer); });
on("reconnecting", function (yes) { $("mtg-reconnecting").hidden = !yes; });
on("left", function (e) { if (e.participant) dropTile(e.participant.identity); });

// The host's choices: a chime as people come and go, the count of people.
on("joined", function () { if (state("sound_on_join")) joinSound(); });
on("left", function () { if (state("sound_on_join")) leaveSound(); });
function count() {
  var badge = document.querySelector("#btn-people .tbtn-badge");
  if (badge && state("show_count") === false && !isHost()) badge.hidden = true;
}
["meta", "joined", "left", "connected"].forEach(function (name) { on(name, count); });
on("moving", function () {
  Array.from(document.querySelectorAll(".tile")).forEach(function (t) { if (t.dataset.id !== M.me) dropTile(t.dataset.id); });
});

// Speaking: the outline at once; the speaker view's big tile and the
// gallery's first page follow more calmly, so the picture doesn't jump.
on("speakers", function (speakers) {
  speaking(speakers.map(function (p) { return p.identity; }));
  heard(speakers);
  var now = Date.now();
  if (M.view === "speaker" && featured() !== lastFeatured) {
    lastFeatured = featured();
    schedule();
  } else if (M.view === "gallery" && now - lastReorder > 3000) {
    lastReorder = now;
    schedule();
  }
});

// ———— the view menu ————

function syncViewMenu() {
  $("view-label").textContent = M.view === "speaker" ? "Speaker" : "Gallery";
  document.querySelectorAll("[data-view]").forEach(function (b) {
    if (b.classList.contains("menuopt")) b.classList.toggle("is-active", b.dataset.view === M.view);
  });
  $("opt-hide-self").classList.toggle("is-active", !!pref("hide_self"));
  $("opt-hide-novideo").classList.toggle("is-active", !!pref("hide_non_video"));
}

// Choosing in the view menu closes it (menus.js leaves a menu open for clicks inside).
function closeViewMenu() {
  var menu = document.querySelector(".mtg-viewmenu");
  menu.classList.remove("is-open");
  menu.querySelector(".menupop").hidden = true;
  menu.querySelector(".menubtn").setAttribute("aria-expanded", "false");
}

document.querySelectorAll(".menuopt[data-view]").forEach(function (b) {
  b.addEventListener("click", function () { setView(b.dataset.view); closeViewMenu(); });
});
$("opt-hide-self").addEventListener("click", function () { setPref("hide_self", !pref("hide_self")); syncViewMenu(); });
$("opt-hide-novideo").addEventListener("click", function () {
  setPref("hide_non_video", !pref("hide_non_video"));
  syncViewMenu();
});
on("view", syncViewMenu);

// ———— full screen and picture in picture ————

function fullscreen() {
  var on_ = !document.fullscreenElement;
  var done = on_ ? document.documentElement.requestFullscreen() : document.exitFullscreen();
  if (done && done.catch) done.catch(function () {});
}
$("btn-fullscreen").addEventListener("click", fullscreen);
$("btn-fullscreen").hidden = !document.fullscreenEnabled;
document.addEventListener("fullscreenchange", function () {
  $("btn-fullscreen").classList.toggle("is-off", !!document.fullscreenElement);
});
on("fullscreen", fullscreen);

$("opt-pip").hidden = !document.pictureInPictureEnabled;
$("opt-pip").addEventListener("click", function () {
  closeViewMenu();
  var tile = document.querySelector('.tile[data-id="' + (featured() || "") + '"] video') ||
    document.querySelector(".tile.has-video video");
  if (!tile) { toastError(new Error("Nobody's video is on to show.")); return; }
  tile.requestPictureInPicture().catch(toastError);
});

