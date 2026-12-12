/* A theater's full screen, as the desktop app's (cinema.rs): the film fills
 * the screen. The View menu shows the film alone, the film with everyone in
 * a strip under it that scrolls sideways, or everyone in Speaker or Gallery
 * in place of the film.
 *
 * The sidebar floats over the film on the right, Chat and Participants, on
 * a shade that darkens toward the edge, as solid as chosen. Pinned, it
 * stays; unpinned, it slides away and comes back while the pointer is at
 * the right edge or on it, or for a few seconds when a private message
 * arrives. It can sit beside the film instead, on solid black, the film
 * shrinking to make room while it is pinned.
 *
 * The meeting's own bars come to the edges: the top bar while the pointer
 * is at the top, the toolbar (with the film's controls over it) while it
 * nears the bottom, or both always, the film fitting between them. Small
 * handles show where to point, and fade while the pointer rests. What
 * shows is classes on the meeting; meeting-cinema.css places it. The
 * buttons that change it are m-cinema-controls.js. */
import { M, on, emit, state } from "./m-core.js";
import { local } from "./m-prefs.js";
import { openPanel, closePanel } from "./m-ui.js";
import { schedule } from "./m-layout.js";

var EDGE = 24;          // the strip at the right edge that brings the chat out
var FOOT = 96;          // how near the bottom brings the toolbar up
var EDGE_FOOT = 12;     // the same with the strip or the film's controls there
var HEAD = 48;          // how near the top brings the top bar down
var GAP = 8;
var INSET = 16;
var STRIP_H = 84;
var PEEK = 5000;
var IDLE = 2500;

var mtg = document.getElementById("mtg");
var C = M.cinema = { on: false, show: "film", pinned: true, out: false, low: false, high: false, pointed: false, peekUntil: 0, moved: 0 };
var before = null;      // the sidebar shown before full screen, for after it
var timer = 0;
var last = "";

// What this browser keeps: where the chat sits, how solid it is, and
// whether the bars and the film's controls stay out.
export var keep = {
  beside: function () { return local("theater-chat-beside") === "1"; },
  held: function () { return local("theater-controls-pinned") === "1"; },
  film: function () { return local("theater-film-controls") === "1"; },
  shade: function () {
    var v = parseFloat(local("theater-chat-shade"));
    return isNaN(v) ? 0.85 : Math.min(1, Math.max(0.1, v));
  },
};

function px(name) { return parseFloat(getComputedStyle(mtg).getPropertyValue(name)) || 0; }
function chatOut() { return C.pinned || C.pointed || Date.now() < C.peekUntil; }
function strip() { return C.show === "film-people" && !!document.querySelector("#strip .tile"); }
function filmOut() { return keep.film() && !!M.sharing; }

function filmBarH() {
  var bar = document.querySelector("#share-frame .th-bar");
  return bar && bar.offsetHeight ? bar.offsetHeight : 46;
}

// How near the foot brings the toolbar out, and how high keeps it out: with
// the strip of people or the film's controls along the foot, only its very
// edge brings it, so pointing at them doesn't.
function foot() {
  var stripH = strip() ? STRIP_H + 2 * GAP : 0;
  var film = filmOut() ? filmBarH() + INSET : 0;
  return { near: stripH || film ? EDGE_FOOT : FOOT, dock: px("--bar-h") + stripH + film };
}

// The pointer moved to `x`, `y`: which bars it brings out.
function point(x, y) {
  var w = window.innerWidth, h = window.innerHeight, panelW = px("--panel-w");
  var reach = C.pointed || chatOut() ? panelW : EDGE;
  C.pointed = !C.pinned && x > w - reach;
  // On the sidebar, the bars stay as they are.
  if (chatOut() && x > w - panelW) return;
  var f = foot();
  C.low = y > h - (C.low ? f.dock : f.near);
  C.high = y < (C.high ? px("--top-h") + GAP : HEAD);
}

// The classes that say what shows, each on or off.
function flags() {
  var on_ = C.on, held = keep.held();
  var both = function (yes) { return on_ && yes; };
  return {
    "is-cinema": on_, "chat-out": C.out, "chat-pinned": both(C.pinned), "is-beside": keep.beside(),
    "bars-held": held, "top-out": both(held || C.high), "bar-out": both(held || C.low),
    "film-out": both(filmOut()), "has-strip": both(strip()), "is-idle": both(Date.now() - C.moved > IDLE),
  };
}

// Puts what shows on the meeting as classes, and says so when it changed.
function apply() {
  C.out = C.on && chatOut();
  var all = flags();
  Object.keys(all).forEach(function (name) { mtg.classList.toggle(name, all[name]); });
  mtg.dataset.show = C.on ? C.show : "";
  mtg.style.setProperty("--shade", keep.shade());
  var now = JSON.stringify(all) + C.show;
  if (now !== last) { last = now; emit("cinema"); }
}

function wake() {
  clearTimeout(timer);
  timer = setTimeout(apply, Math.max(IDLE, C.peekUntil - Date.now()) + 50);
}

// While a menu or a dialog is open, what is out stays out and what is away
// stays away, so the menu stays by what opened it.
function popOpen() { return !!document.querySelector(".menupop:not([hidden]), dialog[open]"); }

document.addEventListener("mousemove", function (e) {
  if (!C.on) return;
  C.moved = Date.now();
  if (!popOpen()) point(e.clientX, e.clientY);
  apply();
  wake();
}, { passive: true });

// In or out of full screen, as the page is: each time in starts with the
// sidebar pinned, out ends as it was before.
function sync() {
  var on_ = !!state("theater") && !!document.fullscreenElement;
  if (on_ !== C.on) {
    C.on = on_;
    C.low = C.high = C.pointed = false;
    C.moved = Date.now();
    if (on_) {
      before = M.panel;
      C.pinned = true;
      openPanel(M.panel || "chat");
    } else if (before) openPanel(before);
    else closePanel();
    schedule();
  }
  apply();
  wake();
}

document.addEventListener("fullscreenchange", sync);
on("meta", sync);

on("cinema-pin", function (yes) {
  C.pinned = yes;
  C.pointed = false;
  C.peekUntil = 0;
  if (yes && M.panel === "chat") emit("chat-seen");
  apply();
});
// A private message came: an unpinned sidebar comes out for a moment.
on("chat-peek", function () {
  if (!C.on || C.pinned) return;
  C.peekUntil = Date.now() + PEEK;
  apply();
  wake();
});
on("cinema-show", function (show) { C.show = show; schedule(); apply(); emit("view"); });
on("cinema-change", apply);
on("share-shown", function (active) { M.sharing = !!active; apply(); });
on("rendered", apply);
