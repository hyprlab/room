/* A sketch: the strokes on one surface (the whiteboard, or annotation on
 * one person's shared screen), changed by my own drawing and by messages
 * from the others. send(msg) carries my changes out; redraw() repaints. A
 * pen stroke goes out as it is drawn, in small batches of points. */
import { M } from "./m-core.js";
import { slim } from "./m-draw.js";

export function Sketch(send, redraw) {
  this.send = send;
  this.redraw = redraw;
  this.strokes = [];
  this.history = [];   // my own changes, for undo
  this.live = null;    // the pen stroke being drawn
  this.pending = [];
  this.timer = 0;
}

var S = Sketch.prototype;

S.find = function (id) {
  for (var i = 0; i < this.strokes.length; i++) if (this.strokes[i].id === id) return this.strokes[i];
  return null;
};

S.remove = function (ids) {
  var gone = [];
  this.strokes = this.strokes.filter(function (s) {
    if (ids.indexOf(s.id) === -1) return true;
    gone.push(s);
    return false;
  });
  return gone;
};

S.put = function (s) {
  if (s && s.id && Array.isArray(s.pts) && !this.find(s.id)) this.strokes.push(s);
};

var APPLY = {
  begin: function (sk, msg) { sk.put(msg.s); },
  add: function (sk, msg) { sk.put(msg.s); },
  pts: function (sk, msg) {
    var s = sk.find(msg.id);
    if (s && Array.isArray(msg.pts)) s.pts = s.pts.concat(msg.pts);
  },
  erase: function (sk, msg) { sk.remove(msg.ids || []); },
  clear: function (sk) { sk.strokes = []; }
};

// A message from someone else; false if it isn't a drawing message.
S.apply = function (msg) {
  if (!APPLY[msg.type]) return false;
  APPLY[msg.type](this, msg);
  this.redraw();
  return true;
};

S.flush = function () {
  clearTimeout(this.timer);
  this.timer = 0;
  if (this.live && this.pending.length) this.send({ type: "pts", id: this.live.id, pts: this.pending });
  this.pending = [];
};

S.begin = function (s) {
  this.strokes.push(s);
  this.live = s;
  this.history.push({ added: [s.id] });
  this.send({ type: "begin", s: s });
  this.redraw();
};

S.extend = function (pt) {
  if (!this.live) return;
  this.live.pts.push(pt);
  this.pending.push(pt);
  if (!this.timer) this.timer = setTimeout(this.flush.bind(this), 40);
  this.redraw();
};

S.finish = function () {
  this.flush();
  this.live = null;
};

S.add = function (s) {
  this.strokes.push(s);
  this.history.push({ added: [s.id] });
  this.send({ type: "add", s: slim(s) });
  this.redraw();
};

S.eraseIds = function (ids, remember) {
  var gone = this.remove(ids);
  if (!gone.length) return;
  if (remember) this.history.push({ erased: gone });
  this.send({ type: "erase", ids: gone.map(function (s) { return s.id; }) });
  this.redraw();
};

S.erase = function (ids) { this.eraseIds(ids, true); };

S.undo = function () {
  var last = this.history.pop();
  if (!last) return;
  if (last.added) this.eraseIds(last.added, false);
  var self = this;
  (last.erased || []).forEach(function (s) {
    self.put(s);
    self.send({ type: "add", s: slim(s) });
  });
  this.redraw();
};

// Everything (and everyone's), or with mine set only what I drew.
S.clear = function (mine) {
  if (mine) {
    this.eraseIds(this.strokes.filter(function (s) { return s.by === M.me; }).map(function (s) { return s.id; }), true);
    return;
  }
  this.strokes = [];
  this.history = [];
  this.send({ type: "clear" });
  this.redraw();
};

S.load = function (strokes, append) {
  if (!append) this.strokes = [];
  var self = this;
  (strokes || []).forEach(function (s) { self.put(s); });
  this.redraw();
};

S.reset = function () {
  this.flush();
  this.strokes = [];
  this.history = [];
  this.live = null;
};
