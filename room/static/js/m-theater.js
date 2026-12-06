/* Theater: a meeting for watching something together (options.py's
 * "theater"). The stage is a screen, always: before the show a marquee,
 * with the host's buttons to play a video file or share a screen; during it
 * the film or the screen, with its controls over it (m-player.js for the
 * host's own film, m-watch.js for everyone else); beneath it the people who
 * are on (m-layout.js). Chat opens beside it, and in full screen the bars
 * step aside until the mouse moves. The controls' parts are made here. */
import { M, on, emit, el, icon, state, isHost, phone } from "./m-core.js";
import { openPanel } from "./m-ui.js";
import { canShare } from "./m-media.js";
import { toggleShare } from "./m-toolbar.js";
import { pickFilm, canStream } from "./m-film.js";
import { rainOver } from "./m-rain.js";

var $ = function (id) { return document.getElementById(id); };
var mtg = $("mtg");
var frame = $("share-frame");
var marquee = el("div", "marquee");
var opened = false;
var idleTimer = 0;

export function theater() { return !!state("theater"); }

// ———— the controls' parts ————

export function ctl(name, label, fn) {
  var b = el("button", "th-btn");
  b.type = "button";
  b.title = label;
  b.setAttribute("aria-label", label);
  b.appendChild(icon(name));
  b.addEventListener("click", function (e) { e.stopPropagation(); fn(b); });
  return b;
}

export function swapIcon(btn, name, label) {
  btn.textContent = "";
  btn.appendChild(icon(name));
  btn.title = label;
  btn.setAttribute("aria-label", label);
}

export function slider(cls, label, max, step, onInput) {
  var range = el("input", "th-range " + cls);
  range.type = "range";
  range.min = "0";
  range.max = String(max);
  range.step = String(step);
  range.setAttribute("aria-label", label);
  range.addEventListener("input", function () { onInput(parseFloat(range.value)); fill(range); });
  return range;
}

// The played part of a range, drawn with a gradient.
export function fill(range) {
  var max = parseFloat(range.max) || 1;
  range.style.setProperty("--done", (100 * parseFloat(range.value || 0) / max).toFixed(2) + "%");
}

// Frames a second a <video> shows, counted as they are drawn.
export function frameCounter(video, report) {
  var frames = 0, since = performance.now(), live = true;
  function tick() {
    if (!live) return;
    frames++;
    var now = performance.now();
    if (now - since >= 1000) {
      report(Math.round(frames * 1000 / (now - since)));
      frames = 0;
      since = now;
    }
    video.requestVideoFrameCallback(tick);
  }
  if (video.requestVideoFrameCallback) video.requestVideoFrameCallback(tick);
  return function () { live = false; };
}

export function sizeName(height) { return height >= 2000 ? "4K" : height ? height + "p" : ""; }

// ———— the marquee, before the show ————

function action(cls, name, label, fn) {
  var b = el("button", "btn " + cls);
  b.type = "button";
  b.append(icon(name), el("span", "", label));
  b.addEventListener("click", fn);
  return b;
}

function drawMarquee() {
  marquee.textContent = "";
  var card = el("div", "marquee-card");
  var mark = el("span", "marquee-mark");
  mark.appendChild(icon("film"));
  card.append(mark, el("p", "marquee-kicker", "Theater"), el("h2", "marquee-title", M.meta.topic || "Theater"));
  if (!isHost()) {
    card.appendChild(el("p", "marquee-text", "The show starts when the host plays something. Chat and react in the meantime."));
  } else {
    card.appendChild(el("p", "marquee-text", canStream()
      ? "Play a video file from this computer: it streams at its own quality and frame rate, up to 60 frames a second. Or share a screen or a window."
      : "This browser can't stream a video file; Chrome, Edge and Firefox can. You can share a screen or a window."));
    var row = el("div", "marquee-actions");
    if (canStream()) row.appendChild(action("btn--primary", "film", "Play a video file", pickFilm));
    if (canShare()) row.appendChild(action("btn--ghost", "share", "Share a screen", function () { toggleShare(true); }));
    card.appendChild(row);
  }
  marquee.appendChild(card);
}

function showMarquee(yes) {
  if (!yes) { marquee.remove(); return; }
  drawMarquee();
  if (marquee.parentNode !== frame) frame.appendChild(marquee);
}

on("share-shown", function (active) {
  if (!theater()) { marquee.remove(); return; }
  rainOver(frame);
  showMarquee(!active && !M.board);
});
on("board", function () { if (M.board) marquee.remove(); });

// ———— the room around it ————

function dress() {
  var on_ = theater();
  mtg.classList.toggle("is-theater", on_);
  $("mtg-theater").hidden = !on_;
  if (!on_) return;
  if (marquee.parentNode) drawMarquee();
  // Chat beside the screen from the start, where there is room for both.
  if (!opened && !phone() && !M.panel) openPanel("chat");
  opened = true;
}

on("connected", dress);
on("meta", dress);

// In full screen the top bar and the toolbar fade after a few still seconds.
function wake() {
  mtg.classList.remove("is-idle");
  clearTimeout(idleTimer);
  if (!theater() || !document.fullscreenElement) return;
  idleTimer = setTimeout(function () {
    if (!document.querySelector(".menupop:not([hidden]), dialog[open]")) mtg.classList.add("is-idle");
  }, 3000);
}

["mousemove", "keydown", "touchstart"].forEach(function (name) { document.addEventListener(name, wake, { passive: true }); });
document.addEventListener("fullscreenchange", function () {
  mtg.classList.toggle("is-cinema", theater() && !!document.fullscreenElement);
  wake();
});
