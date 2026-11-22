/* Live captions. Each speaker's own browser turns their own speech into
 * text (the Web Speech API) and sends it to the room; everyone who has
 * captions on sees it over the stage. A speaker's browser only listens while
 * someone in the meeting wants captions, and finished lines are kept as the
 * session's transcript (m-caption-panel.js). */
import { M, on, emit, el, state, isHost, displayName, post } from "./m-core.js";
import { isOn } from "./m-media.js";
import { pref } from "./m-prefs.js";
import { addLine } from "./m-caption-panel.js";
import { toast } from "./toast.js";

var Recognition = window.SpeechRecognition || window.webkitSpeechRecognition;
var box = document.getElementById("captions");
var encoder = new TextEncoder();
var shown = false;
var wanters = new Set();      // identities that have captions on
var lines = new Map();        // identity -> {node, timer}
var rec = null;
var broken = false;
var lastInterim = 0;
var told = false;

function allowed() { return state("captions") !== false || isHost(); }

function publish(topic, data, reliable) {
  if (!M.room) return;
  M.room.localParticipant.publishData(encoder.encode(JSON.stringify(data)), { reliable: reliable, topic: topic })
    .catch(function () {});
}

// ———— showing ————

function show(identity, name, text, final) {
  if (!shown || !text) return;
  var line = lines.get(identity);
  if (!line) {
    line = { node: el("div", "caption-line"), timer: 0 };
    lines.set(identity, line);
  }
  line.node.textContent = "";
  line.node.append(el("b", "", name), document.createTextNode(text));
  box.appendChild(line.node);
  while (box.children.length > 3) {
    var oldest = box.firstElementChild;
    lines.forEach(function (l, id) { if (l.node === oldest) lines.delete(id); });
    oldest.remove();
  }
  clearTimeout(line.timer);
  line.timer = setTimeout(function () { line.node.remove(); lines.delete(identity); }, final ? 5000 : 8000);
  box.hidden = false;
}

function clearLines() {
  lines.forEach(function (l) { clearTimeout(l.timer); l.node.remove(); });
  lines.clear();
}

// ———— listening to my own microphone ————

function shouldListen() {
  return !!(Recognition && !broken && M.room && wanters.size && allowed() && isOn("mic"));
}

function heard(e) {
  for (var i = e.resultIndex; i < e.results.length; i++) {
    var result = e.results[i];
    var text = result[0].transcript.trim();
    if (!text) continue;
    var name = displayName(M.room.localParticipant);
    if (result.isFinal) {
      publish("caption", { text: text, final: true }, true);
      show(M.me, name, text, true);
      addLine(name, text);
      post("transcript", { text: text }).catch(function () {});
    } else if (Date.now() - lastInterim > 250) {
      lastInterim = Date.now();
      publish("caption", { text: text, final: false }, false);
      show(M.me, name, text, false);
    }
  }
}

function failed(e) {
  if (e.error === "not-allowed" || e.error === "service-not-allowed" || e.error === "language-not-supported") {
    broken = true;
    toast("Captions can't be made from your microphone in this browser.", null, null, true);
  }
}

function startListening() {
  rec = new Recognition();
  rec.continuous = true;
  rec.interimResults = true;
  rec.lang = navigator.language || "en-US";
  rec.onresult = heard;
  rec.onerror = failed;
  rec.onend = function () {
    rec = null;
    if (shouldListen()) setTimeout(sync, 400);
  };
  try { rec.start(); } catch (_) { rec = null; }
}

export function sync() {
  var listen = shouldListen();
  if (listen && !rec) startListening();
  else if (!listen && rec) { var r = rec; rec = null; r.onend = null; try { r.stop(); } catch (_) {} }
}

// ———— turning captions on and off ————

function announce() { publish("caption-want", { want: shown }, true); }

export function setCaptions(on_) {
  if (on_ && !allowed()) {
    toast("The host has turned captions off.", null, null, true);
    return;
  }
  shown = on_;
  box.hidden = !shown;
  if (shown) wanters.add(M.me);
  else { wanters.delete(M.me); clearLines(); }
  announce();
  sync();
  emit("captions", shown);
  if (shown && !told) {
    told = true;
    toast(Recognition ? "Captions on. Each person's browser makes their own captions."
      : "This browser can't make captions; others' captions still show.");
  }
}

export function captionsOn() { return shown; }

on("captions-toggle", function () { setCaptions(!shown); });

on("data:caption", function (e) {
  var d = e.data;
  if (!e.from || typeof d.text !== "string") return;
  var text = d.text.slice(0, 500);
  show(e.from.identity, displayName(e.from), text, !!d.final);
  if (d.final) addLine(displayName(e.from), text);
});

on("data:caption-want", function (e) {
  if (!e.from) return;
  if (e.data.want) wanters.add(e.from.identity);
  else wanters.delete(e.from.identity);
  sync();
});

on("connected", function () {
  wanters.clear();
  if (pref("captions") || shown) setCaptions(true);
  else sync();
});
on("joined", function () { if (shown) announce(); });
on("left", function (e) {
  if (e.participant) wanters.delete(e.participant.identity);
  sync();
});
on("meta", function () {
  if (shown && !allowed()) setCaptions(false);
  else sync();
});
["media", "track"].forEach(function (name) { on(name, sync); });
on("gone", function () {
  wanters.clear();
  clearLines();
  sync();
});

