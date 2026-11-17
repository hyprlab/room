/* The whiteboard: a shared drawing surface that takes the stage like a
 * shared screen. Opening it opens it for everyone; the person who opened it
 * or a host closes it for everyone, anyone else only hides it for
 * themselves. A host can make it view-only. Someone who joins later gets
 * the whole board from the person who has been here longest. */
import { M, on, emit, el, icon, state, isHost } from "./m-core.js";
import { publish, chunks, firstToAnswer, drawAll, drawStroke } from "./m-draw.js";
import { Sketch } from "./m-sketch.js";
import { toolbar, pad, toolButton } from "./m-drawpad.js";
import { confirmBox } from "./m-ui.js";
import { toast } from "./toast.js";

var TOPIC = "wb";
var frame = document.getElementById("share-frame");
var board = { open: false, by: "", locked: false, hidden: false };
var queued = false;

var root = el("div", "board");
var stageBox = el("div", "board-stage");
var area = el("div", "board-area");
var canvas = el("canvas");
var note = el("p", "board-note", "View only: the host has locked the whiteboard.");
area.appendChild(canvas);
stageBox.append(area, note);

var sk = new Sketch(function (msg) { publish(TOPIC, msg); }, redraw);
var undoBtn = toolButton(icon("undo"), "Undo", function () { sk.undo(); });
var clearBtn = toolButton(icon("delete"), "Clear the whiteboard", askClear);
var lockBtn = toolButton(icon("lock"), "Make view-only", toggleLock);
var saveBtn = toolButton(icon("download"), "Save as an image", save);
var closeBtn = toolButton(icon("close"), "Close the whiteboard", function () { emit("board-toggle"); });
var bar = toolbar({ extras: [undoBtn, clearBtn, lockBtn, saveBtn, closeBtn] });
var drawing = pad(canvas, area, sk, bar.tools, canDraw, redraw);
root.append(bar.el, stageBox);

function canDraw() { return board.open && (!board.locked || isHost() || board.by === M.me); }
function canClose() { return board.by === M.me || isHost(); }

function redraw() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(function () {
    queued = false;
    if (board.open) drawAll(canvas, sk.strokes, drawing.preview, "#FFFFFF");
  });
}

// The 16:9 surface, as large as fits, centered.
function fit() {
  var w = stageBox.clientWidth, h = stageBox.clientHeight;
  if (!w || !h) return;
  var aw = Math.min(w, h * 16 / 9), ah = aw * 9 / 16;
  area.style.width = aw + "px";
  area.style.height = ah + "px";
  area.style.left = (w - aw) / 2 + "px";
  area.style.top = (h - ah) / 2 + "px";
  redraw();
}
new ResizeObserver(fit).observe(stageBox);

function refreshBar() {
  clearBtn.hidden = !canClose();
  lockBtn.hidden = !isHost();
  lockBtn.textContent = "";
  lockBtn.appendChild(icon(board.locked ? "unlock" : "lock"));
  lockBtn.title = board.locked ? "Let everyone draw" : "Make view-only";
  lockBtn.setAttribute("aria-label", lockBtn.title);
  closeBtn.title = canClose() ? "Close the whiteboard for everyone" : "Hide the whiteboard";
  closeBtn.setAttribute("aria-label", closeBtn.title);
  note.hidden = canDraw();
  root.classList.toggle("is-locked", !canDraw());
}

function show() {
  if (!root.isConnected) frame.appendChild(root);
  M.board = true;
  refreshBar();
  emit("board");
  requestAnimationFrame(fit);
}

function hide() {
  root.remove();
  M.board = null;
  emit("board");
}

function openBoard(by, announce) {
  board.open = true;
  board.by = by;
  board.hidden = false;
  if (announce) publish(TOPIC, { type: "open", by: M.me });
  show();
}

function closeBoard(announce) {
  if (!board.open) return;
  board.open = board.locked = false;
  board.by = "";
  sk.reset();
  if (announce) publish(TOPIC, { type: "close" });
  hide();
}

function toggle() {
  if (!M.room) return;
  if (!board.open) {
    if (state("whiteboard") === false && !isHost()) toast("The host has turned the whiteboard off.", null, null, true);
    else openBoard(M.me, true);
  } else if (board.hidden) {
    board.hidden = false;
    show();
  } else if (canClose()) {
    closeBoard(true);
  } else {
    board.hidden = true;
    hide();
    toast("The whiteboard is hidden for you. Open it again from More.");
  }
}

function askClear() {
  confirmBox("Clear the whiteboard?", "Everyone's drawing is erased.", "Clear").then(function (yes) {
    if (yes) sk.clear(false);
  });
}

function toggleLock() {
  board.locked = !board.locked;
  publish(TOPIC, { type: "lock", on: board.locked });
  refreshBar();
}

function save() {
  var out = document.createElement("canvas");
  out.width = 1920;
  out.height = 1080;
  var ctx = out.getContext("2d");
  ctx.fillStyle = "#FFFFFF";
  ctx.fillRect(0, 0, out.width, out.height);
  sk.strokes.forEach(function (s) { drawStroke(ctx, s, out.width, out.height); });
  out.toBlob(function (blob) {
    var a = el("a");
    a.href = URL.createObjectURL(blob);
    a.download = "whiteboard-" + new Date().toISOString().slice(0, 16).replace(/[:T]/g, "-") + ".png";
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(function () { URL.revokeObjectURL(a.href); }, 5000);
  }, "image/png");
}

// ———— messages from the others ————

function answer(asker) {
  if (!board.open || !firstToAnswer(asker)) return;
  var parts = chunks(sk.strokes);
  parts.forEach(function (strokes, i) {
    publish(TOPIC, { type: "sync", by: board.by, locked: board.locked, strokes: strokes, part: i, of: parts.length }, [asker]);
  });
}

function synced(msg) {
  if (!board.open) openBoard(msg.by || "", false);
  board.locked = !!msg.locked;
  sk.load(msg.strokes, msg.part > 0);
  refreshBar();
}

function trusted(who) { return isHost(who) || who === board.by; }

var HANDLERS = {
  open: function (msg, who) { if (!board.open) openBoard(msg.by || who, false); },
  close: function (msg, who) { if (trusted(who)) closeBoard(false); },
  lock: function (msg, who) {
    if (!isHost(who)) return;
    board.locked = !!msg.on;
    refreshBar();
  },
  "sync-req": function (msg, who) { answer(who); },
  sync: synced,
  clear: function (msg, who) { if (board.open && trusted(who)) sk.apply(msg); }
};

// A message can arrive before its sender's arrival does, without the
// sender attached; the ones that need an answer name their sender.
on("data:" + TOPIC, function (e) {
  var msg = e.data || {};
  var who = e.from ? e.from.identity : msg.who;
  if (!who) return;
  if (HANDLERS[msg.type]) HANDLERS[msg.type](msg, who);
  else if (board.open) sk.apply(msg);
});

// Ask for a board in progress a few times, in case the first ask beats my
// own arrival in the others' browsers.
var asking = [];
on("connected", function () {
  asking.forEach(clearTimeout);
  asking = [800, 3000, 7000].map(function (ms) {
    return setTimeout(function () { if (!board.open && M.room) publish(TOPIC, { type: "sync-req", who: M.me }); }, ms);
  });
});
on("board-toggle", toggle);
on("meta", function () { if (board.open) refreshBar(); });
["moving", "gone"].forEach(function (name) {
  on(name, function () { closeBoard(false); });
});
