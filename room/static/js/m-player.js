/* The host's own film in a theater: the file playing on the stage, the
 * picture the audience gets, with a player's controls. Play, pause and seek
 * go to everyone, since what plays here is what they see; the volume is the
 * host's own, so they can turn it down and still talk over it. */
import { M, on, el } from "./m-core.js";
import { menuAt, item, head } from "./m-ui.js";
import {
  currentFilm, togglePlay, seek, setMonitor, setQuality, quality, QUALITIES, bitrate, stopFilm, pickFilm, clock
} from "./m-film.js";
import { local } from "./m-prefs.js";
import { openReactions } from "./m-reactions.js";
import { ctl, swapIcon, slider, fill, frameCounter, sizeName } from "./m-theater.js";

var frame = document.getElementById("share-frame");
var view = el("div", "film-player");
var bar = el("div", "th-bar th-bar--player");
var shown = null, stopCount = null, dragging = false;

var play = ctl("pause", "Pause for everyone", togglePlay);
var back = ctl("undo", "Back 10 seconds", function () { if (shown) seek(shown.video.currentTime - 10); });
var at = el("span", "th-time", "0:00");
var seekbar = slider("th-seek", "Seek", 1, 0.1, function (v) { seek(v); });
var length = el("span", "th-time", "0:00");
seekbar.addEventListener("pointerdown", function () { dragging = true; });
seekbar.addEventListener("pointerup", function () { dragging = false; });
var timeline = el("div", "th-row th-row--progress");
timeline.append(at, seekbar, length);

var mine = ctl("volume", "Mute it for me", function () { setLevel(level() > 0 ? 0 : 1); });
var loud = slider("th-volume", "My volume (only mine)", 1, 0.05, function (v) { setLevel(v); });
var stats = el("span", "th-stats");
var qual = el("button", "th-btn th-btn--text", "High");
qual.type = "button";
qual.addEventListener("click", function (e) { e.stopPropagation(); qualityMenu(); });
var controls = el("div", "th-row");
controls.append(play, back, mine, loud, el("span", "th-spacer"), stats, qual,
  ctl("smile", "React", function (b) { openReactions(b); }),
  ctl("film", "Play another file", pickFilm),
  ctl("stop", "Stop the film", stopFilm));
bar.append(timeline, controls);

function level() { var v = parseFloat(local("film-monitor")); return isNaN(v) ? 1 : v; }

function setLevel(v) {
  setMonitor(v);
  loud.value = String(v);
  fill(loud);
  swapIcon(mine, v > 0 ? "volume" : "volume-off", v > 0 ? "Mute it for me" : "Unmute it for me");
}

function qualityName() { return (QUALITIES.filter(function (q) { return q[0] === quality(); })[0] || QUALITIES[1])[1]; }

function qualityMenu() {
  var film = currentFilm();
  if (!film) return;
  var v = film.video;
  menuAt(qual, function (pop) {
    pop.appendChild(head("Stream quality, " + sizeName(v.videoHeight) + " at the film's frame rate"));
    QUALITIES.forEach(function (q) {
      var mbps = (bitrate(v.videoWidth, v.videoHeight, q[0]) / 1e6).toFixed(1);
      pop.appendChild(item(q[1] + " · up to " + mbps + " Mbps", function () {
        setQuality(q[0]);
        qual.textContent = q[1];
      }, { on: quality() === q[0] }));
    });
  });
}

function sync() {
  var film = currentFilm();
  if (!film) return;
  var v = film.video;
  var playing = !v.paused && !v.ended;
  swapIcon(play, playing ? "pause" : "play", playing ? "Pause for everyone" : "Play for everyone");
  var known = isFinite(v.duration) && v.duration > 0;
  length.textContent = clock(v.duration);
  seekbar.max = String(known ? v.duration : 1);
  seekbar.disabled = !known;
  if (!dragging) seekbar.value = String(v.currentTime);
  at.textContent = clock(v.currentTime);
  fill(seekbar);
}

function mount(film) {
  if (shown === film) return;
  unmount();
  shown = film;
  view.textContent = "";
  view.append(film.video, bar);
  frame.appendChild(view);
  qual.textContent = qualityName();
  setLevel(level());
  sync();
  stopCount = frameCounter(film.video, function (fps) {
    stats.textContent = sizeName(film.video.videoHeight) + " · " + fps + " fps · " + (film.rate / 1e6).toFixed(1) + " Mbps";
  });
}

function unmount() {
  if (stopCount) stopCount();
  stopCount = null;
  shown = null;
  view.remove();
}

on("share-shown", function (active) {
  var film = currentFilm();
  if (film && active && active.p.identity === M.me) mount(film);
  else unmount();
});
on("film", function (film) { if (!film) unmount(); });
on("film-time", sync);
["timeupdate", "play", "pause", "durationchange"].forEach(function (name) {
  document.addEventListener(name, function (e) { if (shown && e.target === shown.video) sync(); }, true);
});
