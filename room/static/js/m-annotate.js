/* Annotating someone's shared screen: an Annotate button over the share
 * opens the drawing tools, and a transparent canvas lies exactly over the
 * picture of the screen, so marks stay where they were drawn whatever the
 * window size. Marks are kept per sharer and go when their share stops. */
import { Track } from "livekit-client";
import { M, on, el, icon, state, participant } from "./m-core.js";
import { publish, drawAll, chunks, firstToAnswer } from "./m-draw.js";
import { Sketch } from "./m-sketch.js";
import { toolbar, pad, toolButton } from "./m-drawpad.js";
import { sharedVideo, sharer } from "./m-share.js";

var TOPIC = "anno";
var COLORS = ["#E5484D", "#F5A524", "#30A46C", "#3E63DD", "#FFFFFF", "#111111"];
var frame = document.getElementById("share-frame");
var sketches = new Map();   // sharer's identity -> Sketch
var current = "";
var queued = false;

var overlay = el("div", "annotate is-idle");
var canvas = el("canvas");
overlay.appendChild(canvas);
var button = el("button", "btn btn--xs annotate-btn", "Annotate");
button.type = "button";

function sketchFor(id) {
  if (!sketches.has(id)) {
    sketches.set(id, new Sketch(function (msg) { publish(TOPIC, Object.assign({ sharer: id }, msg)); }, redraw));
  }
  return sketches.get(id);
}
function cur() { return sketchFor(current); }

// The pad draws on whichever share is showing.
var proxy = {
  get strokes() { return cur().strokes; },
  get live() { return cur().live; },
  begin: function (s) { cur().begin(s); },
  extend: function (pt) { cur().extend(pt); },
  finish: function () { cur().finish(); },
  add: function (s) { cur().add(s); },
  erase: function (ids) { cur().erase(ids); }
};

var bar = toolbar({ color: COLORS[0], colors: COLORS, extras: [
  toolButton(icon("undo"), "Undo", function () { cur().undo(); }),
  toolButton(icon("delete"), "Clear my marks", function () { cur().clear(true); }),
  toolButton(icon("close"), "Stop annotating", function () { setDrawing(false); })
] });
bar.el.classList.add("annotate-tools");
var drawing = pad(canvas, overlay, proxy, bar.tools, function () { return !!current && allowed(); }, redraw);

function allowed() { return state("annotation") !== false; }

function redraw() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(function () {
    queued = false;
    if (current && overlay.isConnected) drawAll(canvas, cur().strokes, drawing.preview);
  });
}

function setDrawing(on_) {
  overlay.classList.toggle("is-idle", !on_);
  bar.el.hidden = !on_;
  button.hidden = on_;
  if (on_ && !bar.el.isConnected) frame.appendChild(bar.el);
}
button.addEventListener("click", function () { setDrawing(true); });

// Lay the canvas over the picture the video actually shows (object-fit: contain).
function place() {
  var video = sharedVideo();
  if (!video || !overlay.isConnected) return;
  var fw = frame.clientWidth, fh = frame.clientHeight;
  var vw = video.videoWidth || fw, vh = video.videoHeight || fh;
  var scale = Math.min(fw / vw, fh / vh);
  var w = vw * scale, h = vh * scale;
  overlay.style.left = (fw - w) / 2 + "px";
  overlay.style.top = (fh - h) / 2 + "px";
  overlay.style.width = w + "px";
  overlay.style.height = h + "px";
  redraw();
}
new ResizeObserver(place).observe(frame);

function sharing(id) {
  var p = participant(id);
  return !!(p && p.getTrackPublication(Track.Source.ScreenShare));
}

function detach() {
  setDrawing(false);
  overlay.remove();
  button.remove();
  bar.el.remove();
  current = "";
}

function attachTo(video, who) {
  var fresh = who.identity !== current;
  current = who.identity;
  frame.append(overlay, button);
  button.hidden = !allowed() || !overlay.classList.contains("is-idle");
  video.addEventListener("resize", place);
  video.addEventListener("loadedmetadata", place);
  place();
  if (fresh && !cur().strokes.length) publish(TOPIC, { type: "sync-req", sharer: current, who: M.me });
}

on("share-shown", function () {
  sketches.forEach(function (_, id) { if (!sharing(id)) sketches.delete(id); });
  var video = sharedVideo(), who = sharer();
  if (!video || !who) { detach(); return; }
  attachTo(video, who);
});

on("meta", function () {
  if (!current) return;
  if (!allowed()) setDrawing(false);
  button.hidden = !allowed() || !overlay.classList.contains("is-idle");
  overlay.hidden = !allowed();
});

function answer(msg, who) {
  var sk = sketches.get(msg.sharer);
  if (!sk || !sk.strokes.length || !firstToAnswer(who)) return;
  var parts = chunks(sk.strokes);
  parts.forEach(function (strokes, i) {
    publish(TOPIC, { type: "sync", sharer: msg.sharer, strokes: strokes, part: i }, [who]);
  });
}

on("data:" + TOPIC, function (e) {
  var msg = e.data || {};
  var who = e.from ? e.from.identity : msg.who;
  if (!who || typeof msg.sharer !== "string" || !sharing(msg.sharer)) return;
  if (msg.type === "sync-req") answer(msg, who);
  else if (msg.type === "sync") sketchFor(msg.sharer).load(msg.strokes, msg.part > 0);
  else if (msg.type !== "clear") sketchFor(msg.sharer).apply(msg);
});

["moving", "gone"].forEach(function (name) {
  on(name, function () { detach(); sketches.clear(); });
});

