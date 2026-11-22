/* Drawing shared between browsers, for the whiteboard and for annotating a
 * shared screen: what a stroke is, how it is drawn and hit, and a sketch,
 * the list of strokes kept in step by small messages. Coordinates are
 * fractions of the surface (0..1), so every screen size draws the same. */
import { M, everyone } from "./m-core.js";

export var COLORS = ["#111111", "#E5484D", "#F5A524", "#30A46C", "#3E63DD", "#8E4EC6"];
export var SIZES = { s: 0.003, m: 0.006, l: 0.012 };
var TEXT = { s: 0.03, m: 0.045, l: 0.07 };
var LIMIT = 12000;   // characters per message, well under LiveKit's packet size
var encoder = new TextEncoder();
var counter = 0;

function round(v) { return Math.round(Math.max(0, Math.min(1, v)) * 10000) / 10000; }
export function point(x, y) { return [round(x), round(y)]; }

export function newStroke(tool, color, size, pt) {
  counter += 1;
  return { id: M.me + "-" + Date.now().toString(36) + "-" + counter, by: M.me, tool: tool, color: color,
           size: size, pts: [pt] };
}

// ———— drawing ————

function line(ctx, s, w, h) {
  ctx.beginPath();
  ctx.moveTo(s.pts[0][0] * w, s.pts[0][1] * h);
  for (var i = 1; i < s.pts.length; i++) {
    var p = s.pts[i], q = s.pts[i - 1];
    ctx.quadraticCurveTo(q[0] * w, q[1] * h, (p[0] + q[0]) / 2 * w, (p[1] + q[1]) / 2 * h);
  }
  var last = s.pts[s.pts.length - 1];
  ctx.lineTo(last[0] * w, last[1] * h);
  ctx.stroke();
}

function arrow(ctx, s, w, h) {
  var a = s.pts[0], b = s.pts[s.pts.length - 1];
  var x1 = a[0] * w, y1 = a[1] * h, x2 = b[0] * w, y2 = b[1] * h;
  var angle = Math.atan2(y2 - y1, x2 - x1), head = Math.max(10, ctx.lineWidth * 4);
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(x2, y2);
  ctx.moveTo(x2 - head * Math.cos(angle - 0.45), y2 - head * Math.sin(angle - 0.45));
  ctx.lineTo(x2, y2);
  ctx.lineTo(x2 - head * Math.cos(angle + 0.45), y2 - head * Math.sin(angle + 0.45));
  ctx.stroke();
}

function box(s) {
  var a = s.pts[0], b = s.pts[s.pts.length - 1];
  return { x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), w: Math.abs(a[0] - b[0]), h: Math.abs(a[1] - b[1]) };
}

function shape(ctx, s, w, h) {
  var r = box(s);
  ctx.beginPath();
  if (s.tool === "rect") ctx.rect(r.x * w, r.y * h, r.w * w, r.h * h);
  else ctx.ellipse((r.x + r.w / 2) * w, (r.y + r.h / 2) * h, r.w * w / 2, r.h * h / 2, 0, 0, Math.PI * 2);
  ctx.stroke();
}

function fontPx(s, h) { return Math.max(10, (TEXT[s.size] || TEXT.m) * h); }

function text(ctx, s, w, h) {
  ctx.font = "600 " + fontPx(s, h) + "px Inter, system-ui, sans-serif";
  ctx.textBaseline = "top";
  ctx.fillText(s.text || "", s.pts[0][0] * w, s.pts[0][1] * h);
}

var PAINT = { pen: line, hl: line, line: arrowless, arrow: arrow, rect: shape, ellipse: shape, text: text };
function arrowless(ctx, s, w, h) { line(ctx, { pts: [s.pts[0], s.pts[s.pts.length - 1]] }, w, h); }

export function drawStroke(ctx, s, w, h) {
  var paint = PAINT[s.tool];
  if (!paint || !s.pts || !s.pts.length) return;
  ctx.save();
  ctx.strokeStyle = ctx.fillStyle = s.color;
  ctx.lineCap = ctx.lineJoin = "round";
  ctx.lineWidth = Math.max(1, (SIZES[s.size] || SIZES.m) * w * (s.tool === "hl" ? 4 : 1));
  ctx.globalAlpha = s.tool === "hl" ? 0.35 : 1;
  paint(ctx, s, w, h);
  ctx.restore();
}

// Size a canvas to its box at the screen's pixel density; returns its CSS size.
export function fitCanvas(canvas) {
  var dpr = window.devicePixelRatio || 1;
  var w = canvas.clientWidth, h = canvas.clientHeight;
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
  }
  var ctx = canvas.getContext("2d");
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return { ctx: ctx, w: w, h: h };
}

export function drawAll(canvas, strokes, extra, background) {
  var c = fitCanvas(canvas);
  c.ctx.clearRect(0, 0, c.w, c.h);
  if (background) { c.ctx.fillStyle = background; c.ctx.fillRect(0, 0, c.w, c.h); }
  strokes.concat(extra ? [extra] : []).forEach(function (s) { drawStroke(c.ctx, s, c.w, c.h); });
}

// ———— hitting a stroke with the eraser ————

function nearSegment(p, a, b, r) {
  var dx = b[0] - a[0], dy = b[1] - a[1];
  var t = dx || dy ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy))) : 0;
  var x = a[0] + t * dx - p[0], y = a[1] + t * dy - p[1];
  return x * x + y * y < r * r;
}

function outline(s) {
  if (s.tool === "pen" || s.tool === "hl") return s.pts;
  var r = box(s);
  if (s.tool === "text") {
    var tw = (s.text || "").length * (TEXT[s.size] || TEXT.m) * 0.33, th = (TEXT[s.size] || TEXT.m) * 0.6;
    r = { x: s.pts[0][0], y: s.pts[0][1], w: tw, h: th };
  }
  if (s.tool === "line" || s.tool === "arrow") return [s.pts[0], s.pts[s.pts.length - 1]];
  if (s.tool === "ellipse") {
    return Array.from({ length: 25 }, function (_, i) {
      var a = i / 24 * Math.PI * 2;
      return [r.x + r.w / 2 + Math.cos(a) * r.w / 2, r.y + r.h / 2 + Math.sin(a) * r.h / 2];
    });
  }
  return [[r.x, r.y], [r.x + r.w, r.y], [r.x + r.w, r.y + r.h], [r.x, r.y + r.h], [r.x, r.y]];
}

export function hits(s, p, r) {
  var pts = outline(s);
  if (pts.length === 1) return nearSegment(p, pts[0], pts[0], r);
  for (var i = 1; i < pts.length; i++) if (nearSegment(p, pts[i - 1], pts[i], r)) return true;
  return false;
}

// ———— messages ————

export function publish(topic, msg, to) {
  if (!M.room) return;
  var opts = { reliable: true, topic: topic };
  if (to) opts.destinationIdentities = to;
  M.room.localParticipant.publishData(encoder.encode(JSON.stringify(msg)), opts).catch(function () {});
}

// A stroke small enough for one message: long ones lose every other point.
export function slim(s) {
  while (JSON.stringify(s).length > LIMIT && s.pts.length > 2) {
    s = Object.assign({}, s, { pts: s.pts.filter(function (_, i) { return i % 2 === 0 || i === s.pts.length - 1; }) });
  }
  return s;
}

// Strokes in groups that each fit in one message.
export function chunks(strokes) {
  var out = [[]], size = 0;
  strokes.map(slim).forEach(function (s) {
    var n = JSON.stringify(s).length;
    if (size + n > LIMIT && out[out.length - 1].length) { out.push([]); size = 0; }
    out[out.length - 1].push(s);
    size += n;
  });
  return out;
}

// Whether I answer a newcomer's request for the strokes: the person here
// longest, not counting the one asking.
export function firstToAnswer(asker) {
  var here = everyone().filter(function (p) { return p.identity !== asker; });
  here.sort(function (a, b) { return (a.joinedAt || 0) - (b.joinedAt || 0) || a.identity.localeCompare(b.identity); });
  return here.length && here[0].identity === M.me;
}
