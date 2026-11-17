/* Drawing by hand: the tool bar (tools, colors, sizes, undo and whatever
 * the surface adds) and the pad, which turns pointer, touch and pen input
 * on a canvas into strokes on a sketch. */
import { el, icon } from "./m-core.js";
import { COLORS, newStroke, point, hits } from "./m-draw.js";

var NS = "http://www.w3.org/2000/svg";
var GLYPHS = {
  hl: "M5 19h6M14.5 4.5l5 5L10 19H5v-5z",
  line: "M5 19 19 5",
  arrow: "M5 19 19 5M10 5h9v9",
  rect: "M4.5 6.5h15v11h-15z",
  ellipse: "M12 6c4.4 0 8 2.7 8 6s-3.6 6-8 6-8-2.7-8-6 3.6-6 8-6z"
};
var TOOLS = [["pen", "Pen"], ["hl", "Highlighter"], ["line", "Line"], ["arrow", "Arrow"], ["rect", "Rectangle"],
             ["ellipse", "Ellipse"], ["text", "Text"], ["eraser", "Eraser"]];
var SIZE_LABELS = [["s", "Thin", 4], ["m", "Medium", 7], ["l", "Thick", 11]];

function glyph(name) {
  if (!GLYPHS[name]) return icon(name);
  var svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  var path = document.createElementNS(NS, "path");
  path.setAttribute("d", GLYPHS[name]);
  svg.appendChild(path);
  return svg;
}

function dot(px) {
  var svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  var c = document.createElementNS(NS, "circle");
  c.setAttribute("cx", "12");
  c.setAttribute("cy", "12");
  c.setAttribute("r", String(px / 2));
  c.setAttribute("fill", "currentColor");
  svg.appendChild(c);
  return svg;
}

export function toolButton(child, label, fn) {
  var b = el("button", "iconbtn");
  b.type = "button";
  b.title = label;
  b.setAttribute("aria-label", label);
  b.appendChild(child);
  b.addEventListener("click", function (e) { e.stopPropagation(); fn(); });
  return b;
}

function group(bar, items) {
  var g = el("div", "board-group");
  items.forEach(function (i) { g.appendChild(i); });
  bar.appendChild(g);
  return g;
}

// opts: {color, colors, extras: [button elements]}; returns {el, tools}.
export function toolbar(opts) {
  var tools = { tool: "pen", color: opts.color || COLORS[0], size: "m" };
  var bar = el("div", "board-tools");
  var buttons = [];
  function sync() {
    buttons.forEach(function (b) { b.el.classList.toggle("is-active", tools[b.key] === b.value); });
  }
  function choose(key, value, node) {
    buttons.push({ el: node, key: key, value: value });
    node.addEventListener("click", function () { tools[key] = value; sync(); });
    return node;
  }
  group(bar, TOOLS.map(function (t) { return choose("tool", t[0], toolButton(glyph(t[0]), t[1], function () {})); }));
  group(bar, (opts.colors || COLORS).map(function (c) {
    var sw = el("button", "swatch");
    sw.type = "button";
    sw.style.background = c;
    sw.setAttribute("aria-label", "Color " + c);
    return choose("color", c, sw);
  }));
  group(bar, SIZE_LABELS.map(function (s) { return choose("size", s[0], toolButton(dot(s[2]), s[1], function () {})); }));
  group(bar, opts.extras || []);
  sync();
  return { el: bar, tools: tools };
}

// ———— the pad ————

function placeText(layer, sk, tools, pt) {
  var input = el("input", "board-text");
  input.style.left = pt[0] * 100 + "%";
  input.style.top = pt[1] * 100 + "%";
  input.style.color = tools.color;
  input.style.fontSize = { s: 16, m: 22, l: 32 }[tools.size] + "px";
  input.setAttribute("aria-label", "Text to add");
  var done = false;
  function commit(keep) {
    if (done) return;
    done = true;
    var text = input.value.trim().slice(0, 300);
    input.remove();
    if (keep && text) sk.add(Object.assign(newStroke("text", tools.color, tools.size, pt), { text: text }));
  }
  input.addEventListener("keydown", function (e) {
    e.stopPropagation();
    if (e.key === "Enter") commit(true);
    if (e.key === "Escape") commit(false);
  });
  input.addEventListener("blur", function () { commit(true); });
  layer.appendChild(input);
  setTimeout(function () { input.focus(); }, 0);
}

function far(a, b) { return Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) > 0.002; }

// canDraw() says whether I may draw now; onPreview() repaints a shape being dragged.
export function pad(canvas, layer, sk, tools, canDraw, onPreview) {
  var state = { preview: null, down: false };
  function at(e) {
    var r = canvas.getBoundingClientRect();
    return point((e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height);
  }
  function eraseAt(pt) {
    var ids = sk.strokes.filter(function (s) { return hits(s, pt, 0.012); }).map(function (s) { return s.id; });
    if (ids.length) sk.erase(ids);
  }
  canvas.addEventListener("pointerdown", function (e) {
    if (!canDraw() || e.button > 0) return;
    e.preventDefault();
    var pt = at(e);
    if (tools.tool === "text") { placeText(layer, sk, tools, pt); return; }
    canvas.setPointerCapture(e.pointerId);
    state.down = true;
    if (tools.tool === "eraser") eraseAt(pt);
    else if (tools.tool === "pen" || tools.tool === "hl") sk.begin(newStroke(tools.tool, tools.color, tools.size, pt));
    else state.preview = Object.assign(newStroke(tools.tool, tools.color, tools.size, pt), { pts: [pt, pt] });
  });
  canvas.addEventListener("pointermove", function (e) {
    if (!state.down) return;
    var pt = at(e);
    if (tools.tool === "eraser") eraseAt(pt);
    else if (state.preview) { state.preview.pts[1] = pt; onPreview(); }
    else if (sk.live && far(pt, sk.live.pts[sk.live.pts.length - 1])) sk.extend(pt);
  });
  function up() {
    if (!state.down) return;
    state.down = false;
    if (sk.live) sk.finish();
    var shape = state.preview;
    state.preview = null;
    if (shape && far(shape.pts[0], shape.pts[1])) sk.add(shape);
    else onPreview();
  }
  canvas.addEventListener("pointerup", up);
  canvas.addEventListener("pointercancel", up);
  return state;
}
