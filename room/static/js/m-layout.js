/* The stage: gallery pages, speaker view, and a shared screen (or the
 * whiteboard) with a strip of faces. Only tiles on screen are in the page
 * and have their video attached; LiveKit stops sending video nobody can
 * see, and sends each tile the resolution it is drawn at. */
import { Track } from "livekit-client";
import { M, on, emit, everyone, participant, displayName, el, phone, state, isHost } from "./m-core.js";
import { pref } from "./m-prefs.js";
import { tiles, tileFor, attach, detach, refresh, hasVideo, isMuted } from "./m-tiles.js";
import { ordered, featured } from "./m-order.js";

var stage = document.getElementById("stage");
var grid = document.getElementById("grid");
var strip = document.getElementById("strip");
var shareBox = document.getElementById("stage-share");
var shareFrame = document.getElementById("share-frame");
var shareTabs = document.getElementById("share-tabs");
var prev = document.getElementById("page-prev");
var next = document.getElementById("page-next");
var dots = document.getElementById("page-dots");

var page = 0;
var chosenShare = "";
var queued = false;

export function pageSize() {
  if (phone()) return 4;
  if (window.innerWidth < 1100) return Math.min(9, pref("gallery_size"));
  return pref("gallery_size") || 25;
}

// The largest tile of this shape (width / height) that fits n of them in the box.
function fit(n, width, height, gap, ratio) {
  var best = { w: 0, h: 0 };
  for (var cols = 1; cols <= n; cols++) {
    var rows = Math.ceil(n / cols);
    var w = Math.min((width - (cols - 1) * gap) / cols, ((height - (rows - 1) * gap) / rows) * ratio);
    if (w > best.w) best = { w: w, h: w / ratio };
  }
  return best;
}

// 16:9, except a phone held upright, where taller tiles fill the screen two by two.
function size(box, n) {
  var gap = phone() ? 4 : 6;
  var upright = phone() && box.clientHeight > box.clientWidth;
  var ratio = upright ? (n === 1 ? box.clientWidth / Math.max(box.clientHeight, 1) : 3 / 4) : 16 / 9;
  var found = fit(Math.max(n, 1), box.clientWidth - gap * 2, box.clientHeight - gap * 2, gap, ratio);
  box.style.setProperty("--tw", Math.floor(found.w) + "px");
  box.style.setProperty("--th", Math.floor(found.h) + "px");
}

// Put exactly these tiles in this box, in this order, moving as few as possible.
function place(box, ids) {
  var current = Array.prototype.map.call(box.children, function (c) { return c.dataset.id; });
  if (current.join() === ids.join()) return;
  ids.forEach(function (id, i) {
    var tile = tileFor(id);
    if (box.children[i] !== tile) box.insertBefore(tile, box.children[i] || null);
  });
  while (box.children.length > ids.length) box.lastChild.remove();
}

function shares() {
  var found = [];
  everyone().forEach(function (p) {
    var pub = p.getTrackPublication(Track.Source.ScreenShare);
    if (pub && pub.track) found.push({ p: p, track: pub.track });
  });
  return found;
}

function showShare(list) {
  var active = list.filter(function (s) { return s.p.identity === chosenShare; })[0] || list[list.length - 1];
  shareTabs.hidden = list.length < 2;
  shareTabs.textContent = "";
  list.forEach(function (s) {
    var tab = el("button", "share-tab" + (s === active ? " is-active" : ""), displayName(s.p));
    tab.type = "button";
    tab.addEventListener("click", function () { chosenShare = s.p.identity; render(); });
    shareTabs.appendChild(tab);
  });
  emit("share-shown", active);
}

function gallery(ids) {
  var size_ = pageSize();
  var pages = Math.max(1, Math.ceil(ids.length / size_));
  page = Math.min(page, pages - 1);
  var shown = ids.slice(page * size_, page * size_ + size_);
  prev.hidden = page === 0;
  next.hidden = page >= pages - 1;
  dots.hidden = pages < 2;
  stage.classList.toggle("is-paged", pages > 1);
  dots.textContent = (page + 1) + " / " + pages;
  place(grid, shown);
  place(strip, []);
  size(grid, shown.length);
  return shown;
}

function speakerView(ids) {
  var main = featured();
  if (!participant(main)) main = ids[0] || M.me;
  var others = ids.filter(function (id) { return id !== main; }).slice(0, phone() ? 8 : 12);
  place(grid, [main]);
  place(strip, others);
  prev.hidden = next.hidden = dots.hidden = true;
  stage.classList.remove("is-paged");
  size(grid, 1);
  return [main].concat(others);
}

function shareView(ids, list) {
  var shown = ids.slice(0, phone() ? 6 : 8);
  place(grid, []);
  place(strip, shown);
  prev.hidden = next.hidden = dots.hidden = true;
  stage.classList.remove("is-paged");
  if (list.length) showShare(list);
  return shown;
}

// A theater: the screen always, whether or not anything is on it yet, and
// beneath it only the people who are on: a camera, an open microphone, or
// a host. The rest are the audience, watching.
function onStage(id) {
  var p = participant(id);
  return !!p && (hasVideo(p) || !isMuted(p) || isHost(id));
}

// In full screen (m-cinema.js) the film alone, or with everyone under it.
function theaterView(ids, list) {
  var show = M.cinema && M.cinema.on ? M.cinema.show : "";
  var shown = show === "film" ? [] : show === "film-people" ? ids : ids.filter(onStage).slice(0, phone() ? 5 : 10);
  place(grid, []);
  place(strip, shown);
  prev.hidden = next.hidden = dots.hidden = true;
  stage.classList.remove("is-paged");
  stage.classList.toggle("has-strip", shown.length > 0);
  if (list.length) showShare(list);
  else if (!M.board) emit("share-shown", null);
  return shown;
}

// Who is on the stage, and how: the theater's screen, a shared screen, or
// everyone in Speaker or Gallery (a theater's full screen can show everyone
// in place of the film).
function everyoneInstead() { return !!(M.cinema && M.cinema.on && M.cinema.show === "people"); }

function arrange(list) {
  var people = everyoneInstead();
  var theater = !!state("theater") && !people;
  var sharing = !people && (theater || list.length > 0 || !!M.board);
  stage.classList.toggle("is-sharing", sharing);
  stage.classList.toggle("is-theater", theater);
  shareBox.hidden = !sharing;
  if (!sharing && !people) emit("share-shown", null);
  stage.dataset.view = M.view;
  document.getElementById("mtg").dataset.view = M.view;
  var ids = ordered(pageSize());
  if (theater) return theaterView(ids, list);
  if (sharing) return shareView(ids, list);
  return M.view === "speaker" ? speakerView(ids) : gallery(ids);
}

export function render() {
  queued = false;
  if (!M.room) return;
  var shown = arrange(shares());
  tiles.forEach(function (tile, id) { if (shown.indexOf(id) === -1) detach(id); });
  shown.forEach(function (id) {
    var p = participant(id);
    if (p) attach(p);
    var video = tileFor(id).querySelector("video");
    if (video.srcObject && video.paused) video.play().catch(function () {});
  });
  emit("rendered", shown);
}

// Many events can arrive at once (fifty people joining); draw once per frame.
export function schedule() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(render);
}

export function setView(view) { M.view = view; page = 0; schedule(); emit("view"); }

export function turnPage(step) { page = Math.max(0, page + step); schedule(); }

export function togglePin(identity) {
  var at = M.pins.indexOf(identity);
  if (at === -1) M.pins = [identity].concat(M.pins).slice(0, 9);
  else M.pins.splice(at, 1);
  if (at === -1 && M.view === "gallery" && M.pins.length === 1) M.view = "speaker";
  schedule();
}

prev.addEventListener("click", function () { turnPage(-1); });
next.addEventListener("click", function () { turnPage(1); });
new ResizeObserver(schedule).observe(stage);

// Swipe between pages on a touch screen.
var touchX = null;
stage.addEventListener("touchstart", function (e) { touchX = e.touches[0].clientX; }, { passive: true });
stage.addEventListener("touchend", function (e) {
  if (touchX === null || M.view !== "gallery") return;
  var dx = e.changedTouches[0].clientX - touchX;
  touchX = null;
  if (Math.abs(dx) > 60) turnPage(dx < 0 ? 1 : -1);
}, { passive: true });

["joined", "left", "track", "meta", "connected", "prefs", "board"].forEach(function (name) { on(name, schedule); });
on("person", function (e) { refresh(e.participant); });
on("quality", function (e) { refresh(e.participant); });
on("pin", togglePin);
on("left", function (e) { if (e.participant) M.pins = M.pins.filter(function (id) { return id !== e.participant.identity; }); });
