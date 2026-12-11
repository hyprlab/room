/* How a chat message reads, as the desktop app's (chat.rs): a pill, mine
 * on the right and everyone else's on the left, with the message it answers
 * above its text and its reactions beneath; over the first of someone's
 * messages in a row their name and the time. On hover a drawer at its
 * corner holds quick reactions, any emoji (m-emoji.js) and Reply; a
 * right-click replies, reacts, copies, messages the sender privately or
 * deletes. Also the chat saved as text on this computer. */
import { M, el, icon, emit, post, isHost, everyone, copyText } from "./m-core.js";
import { menuAt, pointAt, item, sep } from "./m-ui.js";
import { saveBlob } from "./dom.js";
import { openFile } from "./m-seal.js";
import { toastError } from "./toast.js";
import { openPicker } from "./m-emoji.js";
import { chat } from "./m-convos.js";

var QUICK = ["👏", "👍", "❤️", "😂", "😮", "🎉"];

// Text with its web addresses made into links, built node by node.
export function linked(textValue) {
  var frag = document.createDocumentFragment();
  String(textValue).split(/(https?:\/\/[^\s<]+)/g).forEach(function (part, i) {
    if (i % 2) {
      var a = el("a", "", part);
      a.href = part;
      a.target = "_blank";
      a.rel = "noopener noreferrer";
      frag.appendChild(a);
    } else if (part) frag.appendChild(document.createTextNode(part));
  });
  return frag;
}

function toLabel(m) {
  if (m.to === "everyone") return "to Everyone";
  if (m.to === "hosts") return "to Hosts";
  return m.to === M.me ? "to You (privately)" : "to " + m.toName + " (privately)";
}

// A sealed file: opened here and saved when clicked.
function fileBlock(m, f) {
  var b = el("button", "msg-file");
  b.type = "button";
  b.appendChild(icon("download"));
  b.appendChild(el("span", "", f.name + " (" + Math.max(1, Math.round(f.size / 1024)) + " KB)"));
  b.addEventListener("click", function () {
    openFile(m.file.url, f).then(function (blob) { saveBlob(blob, f.name); }).catch(toastError);
  });
  return b;
}

// What a message says, once open: its text, else its file's name.
export function said(m) {
  if (m.deleted) return "Message deleted";
  if (!m.content) return "Encrypted message";
  return m.content.t || (m.content.f && m.content.f.name) || "";
}

// My `emoji` on the message, or off it when it was there, shown before
// the server answers (chat.py does the same).
export function react(m, emoji) {
  var all = Object.assign({}, m.reactions || {});
  var people = (all[emoji] || []).slice();
  var at = people.indexOf(M.me);
  if (at === -1) people.push(M.me); else people.splice(at, 1);
  if (people.length) all[emoji] = people; else delete all[emoji];
  m.reactions = all;
  emit("chat-redraw", m);
  post("chat/" + m.id + "/react", { emoji: emoji }).catch(function (err) { toastError(err); emit("connected"); });
}

function pills(m) {
  var box = el("div", "msg-reacts");
  Object.keys(m.reactions || {}).forEach(function (emoji) {
    var people = m.reactions[emoji];
    if (!people.length) return;
    var b = el("button", "msg-react" + (people.indexOf(M.me) !== -1 ? " is-mine" : ""));
    b.type = "button";
    b.append(el("span", "msg-react-emoji", emoji), el("span", "", String(people.length)));
    b.addEventListener("click", function () { react(m, emoji); });
    box.appendChild(b);
  });
  return box;
}

function tool(glyph, label, fn) {
  var b = el("button");
  b.type = "button";
  b.title = label;
  b.setAttribute("aria-label", label);
  b.appendChild(icon(glyph));
  b.addEventListener("click", function (e) { e.stopPropagation(); fn(b); });
  return b;
}

function drawer(m) {
  var box = el("div", "msg-tools");
  QUICK.forEach(function (emoji) {
    var b = el("button", "msg-quick", emoji);
    b.type = "button";
    b.title = "React " + emoji;
    b.addEventListener("click", function () { react(m, emoji); });
    box.appendChild(b);
  });
  box.append(
    tool("smile-plus", "Add reaction", function (b) { openPicker(b, function (e) { react(m, e); }); }),
    el("span", "msg-tools-sep"),
    tool("reply", "Reply", function () { emit("chat-reply", m); }));
  return box;
}

// The right-click menu: Reply, Add reaction, Copy text, a private chat
// with the sender, and Delete for mine or a host's.
function menu(m, e) {
  e.preventDefault();
  var at = pointAt(e);
  menuAt(at, function (pop) {
    pop.classList.add("chat-menu");
    pop.appendChild(item("Reply", function () { emit("chat-reply", m); }));
    pop.appendChild(item("Add reaction", function () { openPicker(at, function (x) { react(m, x); }); }));
    pop.appendChild(item("Copy text", function () { copyText(said(m)); }));
    var there = everyone().some(function (p) { return p.identity === m.from; });
    if (m.from !== M.me && there) {
      pop.appendChild(item("Message " + m.fromName + " privately", function () {
        emit("chat-private", { key: m.from, name: m.fromName });
      }));
    }
    if (m.from === M.me || isHost()) {
      pop.appendChild(sep());
      pop.appendChild(item("Delete message", function () { post("chat/" + m.id + "/delete").catch(toastError); }, { danger: true }));
    }
  });
}

function byline(m, mine) {
  var line = el("div", "msg-head");
  if (!mine) line.appendChild(el("span", "msg-from", m.fromName));
  line.appendChild(el("span", "", new Date(m.at).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })));
  return line;
}

// A message's text: what it says, or why it can't be read.
function bodyOf(m) {
  var sealed = !m.deleted && !m.content;
  var body = el("div", "msg-body" + (m.deleted || sealed ? " is-sealed" : ""));
  if (m.deleted) body.textContent = said(m);
  else if (sealed) body.textContent = "Encrypted message: it was sealed before you joined.";
  else body.appendChild(linked(m.content.t || ""));
  return body;
}

function bubble(m) {
  var box = el("div", "msg-bubble");
  var quoted = m.replyTo && chat.messages.get(m.replyTo);
  if (quoted) box.appendChild(el("div", "msg-quote", quoted.fromName + ": " + said(quoted)));
  var body = bodyOf(m);
  if (body.textContent) box.appendChild(body);
  var f = m.content && m.content.f;
  if (m.file && f) box.appendChild(fileBlock(m, f));
  return box;
}

// A message; `prev`, the one before it, decides whether it needs a byline.
export function message(m, prev) {
  var mine = m.from === M.me;
  var node = el("div", "msg" + (mine ? " is-mine" : "") + (m.deleted ? " is-deleted" : ""));
  node.dataset.id = m.id;
  node.tabIndex = -1;  // a tap on a touch screen brings out its drawer
  if (!prev || prev.from !== m.from) node.append(byline(m, mine));
  else node.classList.add("is-more");
  node.appendChild(bubble(m));
  if (!m.deleted) {
    node.append(pills(m), drawer(m));
    node.addEventListener("contextmenu", function (e) { menu(m, e); });
  }
  return node;
}

export function saveChat(messages) {
  var lines = [M.cfg.topic + ", meeting " + M.cfg.pretty];
  Array.from(messages.values()).sort(function (a, b) { return a.id - b.id; }).forEach(function (m) {
    if (m.deleted || !m.content) return;
    var at = new Date(m.at).toLocaleTimeString();
    lines.push(at + " From " + (m.from === M.me ? "Me" : m.fromName) + " " + toLabel(m) + ": " + said(m));
  });
  saveBlob(new Blob([lines.join("\n") + "\n"], { type: "text/plain" }), "chat-" + M.cfg.code + ".txt");
}
