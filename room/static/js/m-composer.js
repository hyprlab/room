/* The message box under the chat, as the desktop app's (composer.rs): it
 * grows a line at a time as the text does, up to 300 pixels, then scrolls.
 * Enter sends and Shift+Enter starts a new line. A message holds 4000
 * characters: the count shows from 3900, yellow, and turns red at 4000,
 * but typing goes on; sending something longer offers to send it as
 * several messages, cut where a paragraph, a line, a sentence or a word
 * ends. Beside it, any emoji (m-emoji.js) and a file to send. */
import { el, icon } from "./m-core.js";
import { openPicker } from "./m-emoji.js";

export var LIMIT = 4000;
var NEAR = 3900;
var MOST = 300;

// Characters, as the desktop app counts them: an emoji is one.
function length(text) { return Array.from(text).length; }

// Where in `head` to end a message: after the latest break, the stronger
// kinds first, so long as it leaves more than half of `head` in it.
function cutAt(head) {
  var half = head.length / 2;
  var found = function (pattern, keep) {
    var i = head.lastIndexOf(pattern);
    return i !== -1 && i + keep > half ? i + keep : -1;
  };
  var ends = ["。", ". ", "! ", "? "].map(function (end) { return found(end, end.trimEnd().length); });
  var picks = [found("\n\n", 0), found("\n", 0), Math.max.apply(null, ends), found(" ", 0)];
  return picks.find(function (i) { return i !== -1; });
}

// `text` as messages of at most `limit` characters each.
export function split(text, limit) {
  var parts = [];
  var rest = text.trim();
  while (length(rest) > limit) {
    var end = Array.from(rest).slice(0, limit).join("").length;
    var cut = cutAt(rest.slice(0, end));
    cut = cut === undefined ? end : cut;
    parts.push(rest.slice(0, cut).trimEnd());
    rest = rest.slice(cut).trimStart();
  }
  if (rest) parts.push(rest);
  return parts;
}

function grouped(n) { return n.toLocaleString("en-US"); }

function button(cls, glyph, label) {
  var b = el("button", "iconbtn " + cls);
  b.type = "button";
  b.title = label;
  b.setAttribute("aria-label", label);
  b.appendChild(icon(glyph));
  return b;
}

// The box's parts, not yet wired.
function parts() {
  var c = {
    box: el("form", "chat-compose"), note: el("div", "chat-split"), reply: el("div", "chat-reply"),
    text: el("textarea"), count: el("div", "chat-count"), file: el("input"),
    emoji: button("chat-emoji", "smile", "Emoji"), attach: button("chat-attach", "attach", "Send a file"),
    sendBtn: button("chat-send", "send", "Send"),
  };
  c.file.type = "file";
  c.file.hidden = true;
  c.sendBtn.type = "submit";
  c.text.rows = 1;
  c.text.setAttribute("aria-label", "Message");
  c.note.hidden = c.reply.hidden = c.count.hidden = true;
  var row = el("div", "chat-row");
  row.append(c.text, c.emoji, c.attach, c.sendBtn, c.file);
  c.box.append(c.note, c.reply, row, c.count);
  return c;
}

// The box's height and count, for what it holds now.
function grow(c) {
  var text = c.text;
  text.style.height = "auto";
  text.style.height = Math.min(text.scrollHeight + 2, MOST) + "px";
  text.style.overflowY = text.scrollHeight + 2 > MOST ? "auto" : "hidden";
  var n = length(text.value);
  c.count.hidden = n < NEAR;
  c.count.classList.toggle("is-over", n >= LIMIT);
  c.count.textContent = grouped(n) + "/" + grouped(LIMIT);
  if (n <= LIMIT) c.note.hidden = true;
}

// Over the box, after Enter on a message too long: send it as several,
// or go back to it.
function offer(c, body, send) {
  var pieces = split(body, LIMIT);
  var n = length(c.text.value);
  c.note.textContent = "";
  var says = el("div", "chat-split-text");
  says.append(icon("info"), el("span", "", "This is " + grouped(n) + " characters. A message holds up to " + grouped(LIMIT) + "."));
  var go = el("button", "btn btn--primary btn--sm", "Send as " + pieces.length + " messages");
  go.type = "button";
  go.addEventListener("click", function () { send(pieces); });
  var back = el("button", "btn btn--ghost btn--sm", "Keep editing");
  back.type = "button";
  back.addEventListener("click", function () { c.note.hidden = true; c.text.focus(); });
  var actions = el("div", "chat-split-actions");
  actions.append(go, back);
  c.note.append(says, actions);
  c.note.hidden = false;
}

// The box: `send(parts)` sends messages in order and `sendFile(file)` one
// file, each a promise.
export function composer(send, sendFile) {
  var c = parts();
  // The box empties at once, ready for the next; what fails comes back.
  var go = function (pieces) {
    var was = c.text.value;
    c.text.value = "";
    grow(c);
    return send(pieces).catch(function () { if (!c.text.value) { c.text.value = was; grow(c); } });
  };
  c.box.addEventListener("submit", function (e) {
    e.preventDefault();
    var body = c.text.value.trim();
    if (!body) return;
    if (length(body) > LIMIT) offer(c, body, go);
    else go([body]);
  });
  c.text.addEventListener("input", function () { grow(c); });
  c.text.addEventListener("keydown", function (e) {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); c.box.requestSubmit(); }
  });
  c.emoji.addEventListener("click", function (e) {
    e.stopPropagation();
    openPicker(c.emoji, function (x) { c.text.value += x; grow(c); c.text.focus(); });
  });
  c.attach.addEventListener("click", function () { c.file.click(); });
  c.file.addEventListener("change", function () {
    if (c.file.files[0]) sendFile(c.file.files[0]).then(function () { c.file.value = ""; });
  });
  return c;
}
