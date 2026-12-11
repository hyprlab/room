/* In a theater, the controls over a film or a screen someone else shows:
 * where the film is (the host's player tells everyone, m-film.js), its
 * volume apart from people's voices, the picture's quality, and how
 * smoothly it arrives. They show while the pointer is over the screen. */
import { Track, VideoQuality } from "livekit-client";
import { M, on, emit, el } from "./m-core.js";
import { local } from "./m-prefs.js";
import { menuAt, item, head } from "./m-ui.js";
import { sharedVideo, filmTitle } from "./m-share.js";
import { clock } from "./m-film.js";
import { openReactions } from "./m-reactions.js";
import { theater, ctl, swapIcon, slider, fill, frameCounter, sizeName } from "./m-theater.js";

var frame = document.getElementById("share-frame");
var bar = el("div", "th-bar th-bar--watch");
var news = {};          // identity -> where their film is, and when that was said
var active = null, stopCount = null, timer = 0;

var at = el("span", "th-time", "0:00");
var seekbar = slider("th-seek", "Where the film is", 1, 0.1, function () {});
seekbar.disabled = true;
var length = el("span", "th-time", "0:00");
var said = el("span", "th-chip", "Paused");
var row = el("div", "th-row th-row--progress");
row.append(at, seekbar, length);

var volume = ctl("volume", "Mute the film", function () { setVolume(volumeLevel() > 0 ? 0 : 1, true); });
var loud = slider("th-volume", "Film volume", 1, 0.05, function (v) { setVolume(v); });
var stats = el("span", "th-stats");
var quality = el("button", "th-btn th-btn--text", "Auto");
quality.type = "button";
quality.addEventListener("click", function (e) { e.stopPropagation(); qualityMenu(null); });
var controls = el("div", "th-row");
controls.append(volume, loud, said, el("span", "th-spacer"), stats, quality,
  ctl("smile", "React", function (b) { openReactions(b); }),
  ctl("fullscreen", "Full screen", function () { emit("fullscreen"); }));
bar.append(row, controls);

// ———— volume, kept apart from voices ————

function volumeLevel() { var v = parseFloat(local("film-volume")); return isNaN(v) ? 1 : v; }

function soundPub() { return active && active.p.getTrackPublication(Track.Source.ScreenShareAudio); }
function picturePub() { return active && active.p.getTrackPublication(Track.Source.ScreenShare); }

function setVolume(v, toggle) {
  if (toggle && v > 0) v = parseFloat(local("film-volume-was")) || 1;
  if (toggle && v === 0) local("film-volume-was", String(volumeLevel()));
  local("film-volume", String(v));
  applyVolume();
}

function applyVolume() {
  var v = volumeLevel(), pub = soundPub();
  if (pub && pub.track) pub.track.setVolume(v);
  loud.value = String(v);
  fill(loud);
  swapIcon(volume, v > 0 ? "volume" : "volume-off", v > 0 ? "Mute the film" : "Unmute the film");
}

// ———— quality: the copies the host sends, largest first ————

function layers() {
  var pub = picturePub();
  var list = ((pub && pub.trackInfo && pub.trackInfo.layers) || []).slice();
  return list.sort(function (a, b) { return b.height - a.height; });
}

function choice() { return local("watch-quality") || "auto"; }

function applyQuality() {
  var pub = picturePub(), chosen = choice();
  if (!pub) return;
  pub.setVideoQuality(chosen === "auto" ? VideoQuality.HIGH : parseInt(chosen, 10));
  var layer = layers().filter(function (l) { return String(l.quality) === chosen; })[0];
  quality.textContent = layer ? sizeName(layer.height) : "Auto";
}

// Beside the quality button, or at a point (the stage's right-click menu).
export function qualityMenu(at) {
  menuAt(at || quality, function (pop) {
    pop.appendChild(head("Picture quality"));
    pop.appendChild(item("Auto", function () { pick("auto"); }, { on: choice() === "auto" }));
    layers().forEach(function (l) {
      var mbps = l.bitrate ? " · " + (l.bitrate / 1e6).toFixed(1) + " Mbps" : "";
      pop.appendChild(item(sizeName(l.height) + mbps, function () { pick(String(l.quality)); }, { on: choice() === String(l.quality) }));
    });
  });
}

function pick(value) { local("watch-quality", value); applyQuality(); }

// ———— where the film is ————

// What the host's player last said about the film on screen, if it is one.
function filmNews() {
  return active && filmTitle(active.p) ? news[active.p.identity] || null : null;
}

function progress() {
  var n = filmNews();
  row.hidden = !n || !n.length;
  said.hidden = !n || n.playing;
  if (row.hidden) return;
  var now = Math.min(n.at + (n.playing ? (Date.now() - n.heard) / 1000 : 0), n.length);
  at.textContent = clock(now);
  length.textContent = clock(n.length);
  seekbar.max = String(n.length);
  seekbar.value = String(now);
  fill(seekbar);
  said.textContent = n.ended ? "The end" : "Paused";
}

on("data:film", function (e) {
  if (!e.from || typeof e.data.at !== "number") return;
  news[e.from.identity] = Object.assign({}, e.data, { heard: Date.now() });
  if (active && active.p.identity === e.from.identity) progress();
});

// ———— showing and hiding ————

// True while someone else's film or screen is on a theater's stage.
export function watching() { return !!active; }

function stop() {
  bar.remove();
  if (stopCount) stopCount();
  stopCount = null;
  clearInterval(timer);
}

on("share-shown", function (shown) {
  var next = shown && shown.p.identity !== M.me && theater() ? shown : null;
  if (next && active && next.track === active.track) return;
  stop();
  active = next;
  if (!active) return;
  frame.appendChild(bar);
  applyVolume();
  applyQuality();
  stats.textContent = "";
  var video = sharedVideo();
  if (video) stopCount = frameCounter(video, function (fps) { stats.textContent = sizeName(video.videoHeight) + " · " + fps + " fps"; });
  timer = setInterval(progress, 500);
  progress();
});

// The film's sound arrives after its picture; give it the chosen volume.
on("track", function () { if (active) { applyVolume(); applyQuality(); } });
on("gone", stop);
