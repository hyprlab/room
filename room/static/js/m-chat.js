/* Meeting chat, as the desktop app's: one conversation at a time, chosen
 * in the row over it (m-convos.js), its messages (m-chat-view.js) and the
 * message box (m-composer.js); files, replies, reactions, deleting, saving
 * the chat, an unread count on the toolbar and a note when a message
 * arrives out of sight. Every message and file is sealed end to end
 * (m-seal.js): the server keeps what it can't read, and each message opens
 * here once its key has come. */
import { M, on, emit, el, icon, post, fetchJson, url, state, isHost, phone } from "./m-core.js";
import { openPanel } from "./m-ui.js";
import { pref } from "./m-prefs.js";
import { toast, toastError } from "./toast.js";
import { chime } from "./m-sound.js";
import { sealMessage, openMessage, sealFile } from "./m-seal.js";
import { message, said, saveChat } from "./m-chat-view.js";
import { chat, convoOf, current, openConvo, unreadTotal, closedBecause, placeholder, drawRow, sorted, EVERYONE } from "./m-convos.js";
import { composer } from "./m-composer.js";

var sec = document.getElementById("sec-chat");
var row = el("div", "convo-row");
var list = el("div", "panel-scroll chat-list");
var off = el("p", "chat-off");
var c = composer(send, sendFile);
sec.append(row, list, c.box, off);

// Whether the chat is on screen now: in full screen, out over the film.
function inSight() { return M.panel === "chat" && (!(M.cinema && M.cinema.on) || M.cinema.out); }

var drawn = new Set();
var queued = 0;
var toBottom = false;

function draw() {
  var stick = toBottom || list.scrollHeight - list.scrollTop - list.clientHeight < 60;
  list.textContent = "";
  var shown = sorted().filter(function (m) { return convoOf(m) === chat.talkingTo; });
  shown.forEach(function (m, i) {
    var node = list.appendChild(message(m, shown[i - 1]));
    if (drawn.size && !drawn.has(m.id)) node.classList.add("is-new");
  });
  drawn = new Set(shown.map(function (m) { return m.id; }));
  if (stick) list.scrollTop = list.scrollHeight;
  toBottom = false;
}

function drawAll() {
  queued = 0;
  drawRow(row);
  var why = closedBecause(current());
  off.textContent = why;
  off.hidden = !why;
  c.box.hidden = !!why;
  c.text.placeholder = placeholder(current());
  c.attach.hidden = !isHost() && state("file_transfer") === false;
  emit("chat-unread", unreadTotal());
  draw();
}

// Draws it all again once, however many messages came this frame; to the
// end of the list when `bottom`.
function refresh(bottom) {
  toBottom = toBottom || !!bottom;
  if (!queued) queued = requestAnimationFrame(drawAll);
}

function noteReply() {
  var m = chat.replyTo && chat.messages.get(chat.replyTo);
  c.reply.hidden = !m;
  c.reply.textContent = "";
  if (!m) return;
  var drop = el("button", "iconbtn");
  drop.type = "button";
  drop.setAttribute("aria-label", "Cancel reply");
  drop.appendChild(icon("close"));
  drop.addEventListener("click", function () { chat.replyTo = null; noteReply(); });
  c.reply.append(icon("reply"), el("span", "", "Replying to " + m.fromName), drop);
}

function add(m, mine) {
  return openMessage(m).then(function (content) {
    m.content = content;
    chat.messages.set(m.id, m);
    refresh(mine);
    return m;
  });
}

// A key came late: the messages it seals open now.
function reopen() {
  chat.messages.forEach(function (m) { if (!m.content && !m.deleted) add(m); });
}

// Sends `parts` to the conversation open, one message each, in order; the
// first answers the message being replied to.
function send(parts) {
  var to = chat.talkingTo;
  var answering = chat.replyTo;
  return parts.reduce(function (done, body, i) {
    return done.then(function () { return sealMessage(to, { t: body }); }).then(function (sealed) {
      return post("chat", { body: sealed, to: to, replyTo: i ? null : answering });
    }).then(function (r) { if (!i) { chat.replyTo = null; noteReply(); } return add(r.message, true); });
  }, Promise.resolve()).catch(function (err) { toastError(err); throw err; });
}

function sendFile(f) {
  var to = chat.talkingTo;
  var form = new FormData();
  form.append("to", to);
  return sealFile(f).then(function (sealed) {
    form.append("file", sealed.blob, "sealed");
    return sealMessage(to, { t: "", f: sealed.info });
  }).then(function (body) {
    form.append("body", body);
    return fetch(url("chat/file"), { method: "POST", body: form, headers: { "X-CSRF": document.querySelector('meta[name="csrf"]').content } });
  })
    .then(function (r) { return r.json().then(function (d) { if (!r.ok) throw new Error(d.error || "The file did not send."); return d; }); })
    .then(function (d) { return add(d.message, true); })
    .catch(toastError);
}

function arrived(data) {
  var fresh = !chat.messages.has(data.message.id);
  add(data.message).then(function (m) { if (fresh) heard(m, data.type); });
}

// A message arrived: unread unless its conversation is in sight.
function heard(m, type) {
  if (m.from === M.me || type !== "chat") return;
  if (pref("chat_sound")) chime();
  var key = convoOf(m);
  if (inSight() && key === chat.talkingTo) return;
  chat.unread[key] = (chat.unread[key] || 0) + 1;
  refresh();
  if (key !== EVERYONE) emit("chat-peek");
  if (!inSight()) toast(m.fromName + ": " + said(m).slice(0, 80), "Open", function () { write(key); });
}

// Shows the conversation `key` with the message box ready to type in.
function write(key, name) {
  openConvo(key, name);
  openPanel("chat");
  if (!window.matchMedia("(hover: none)").matches) c.text.focus();
}

function loadHistory() {
  chat.messages.clear();
  fetchJson("chat").then(function (r) { r.messages.forEach(function (m) { add(m); }); }).catch(function () {});
}

on("chat", arrived);
on("e2ee-key", reopen);
on("connected", loadHistory);
on("convo", function () { drawn.clear(); noteReply(); refresh(true); });
on("chat-redraw", function (m) { chat.messages.set(m.id, m); refresh(); });
on("chat-reply", function (m) { write(convoOf(m)); chat.replyTo = m.id; noteReply(); });
on("chat-private", function (who) { write(who.key, who.name); });
on("chat-to", function (identity) { write(identity); });
on("chat-save", function () { saveChat(chat.messages); });
on("chat-seen", function () { delete chat.unread[chat.talkingTo]; refresh(true); });
on("panel", function (name) {
  if (name !== "chat") return;
  delete chat.unread[chat.talkingTo];
  refresh(true);
  if (!phone() && !window.matchMedia("(hover: none)").matches) c.text.focus();
});
on("meta", function () { refresh(); });
on("joined", function () { refresh(); });
on("left", function () { refresh(); });
