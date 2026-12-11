/* Meeting chat: to everyone, to the hosts, or privately; files, replies,
 * reactions on a message, deleting, saving the chat, an unread count on the
 * toolbar and a note when a message arrives with the panel closed. Every
 * message and file is sealed end to end (m-seal.js): the server keeps what
 * it can't read, and each message opens here once its key has come. */
import { M, on, el, icon, post, fetchJson, url, everyone, displayName, isHost, state } from "./m-core.js";
import { openPanel } from "./m-ui.js";
import { badge } from "./m-toolbar.js";
import { pref } from "./m-prefs.js";
import { toast, toastError } from "./toast.js";
import { chime } from "./m-sound.js";
import { sealMessage, openMessage, sealFile } from "./m-seal.js";
import { headOf, bodyOf, fileBlock, said, saveChat } from "./m-chat-view.js";

var sec = document.getElementById("sec-chat");
var list = el("div", "panel-scroll chat-list");
var compose = el("form", "chat-compose");
var messages = new Map();   // id -> message
var unread = 0;
var replyTo = null;
var QUICK = ["👍", "❤️", "😂", "😮", "👏", "🎉"];

var toSelect = el("select");
toSelect.setAttribute("aria-label", "Send to");
var replyRow = el("div", "chat-reply");
var text = el("textarea");
text.rows = 1;
text.placeholder = "Message";
text.setAttribute("aria-label", "Message");
var file = el("input");
file.type = "file";
file.hidden = true;
var attachBtn = el("button", "iconbtn");
attachBtn.type = "button";
attachBtn.setAttribute("aria-label", "Send a file");
attachBtn.appendChild(icon("attach"));
var sendBtn = el("button", "iconbtn");
sendBtn.type = "submit";
sendBtn.setAttribute("aria-label", "Send");
sendBtn.appendChild(icon("send"));
var off = el("p", "chat-off");
(function build() {
  var to = el("label", "chat-to");
  to.append(el("span", "", "To:"), toSelect);
  var rowEl = el("div", "chat-row");
  rowEl.append(attachBtn, text, sendBtn, file);
  var save = el("button", "link", "Save chat");
  save.type = "button";
  save.addEventListener("click", function () { saveChat(messages); });
  to.appendChild(el("span", "mtg-spacer"));
  to.appendChild(save);
  replyRow.hidden = true;
  compose.append(to, replyRow, rowEl, off);
  sec.append(list, compose);
})();

function tools(m) {
  var box = el("div", "msg-tools");
  QUICK.forEach(function (emoji) {
    var b = el("button", "", emoji);
    b.type = "button";
    b.title = "React " + emoji;
    b.addEventListener("click", function () { post("chat/" + m.id + "/react", { emoji: emoji }).catch(toastError); });
    box.appendChild(b);
  });
  box.appendChild(el("span", "msg-tools-sep"));
  var reply = el("button", "", "↩");
  reply.type = "button";
  reply.title = "Reply";
  reply.addEventListener("click", function () { startReply(m); });
  box.appendChild(reply);
  if (m.from === M.me || isHost()) {
    var del = el("button");
    del.type = "button";
    del.title = "Delete";
    del.appendChild(icon("delete"));
    del.addEventListener("click", function () { post("chat/" + m.id + "/delete").catch(toastError); });
    box.appendChild(del);
  }
  return box;
}

function reactions(m) {
  var box = el("div", "msg-reacts");
  Object.keys(m.reactions || {}).forEach(function (emoji) {
    var people = m.reactions[emoji];
    var b = el("button", "msg-react" + (people.indexOf(M.me) !== -1 ? " is-mine" : ""), emoji + " " + people.length);
    b.type = "button";
    b.addEventListener("click", function () { post("chat/" + m.id + "/react", { emoji: emoji }).catch(toastError); });
    box.appendChild(b);
  });
  return box;
}

function render(m) {
  var node = el("div", "msg" + (m.deleted ? " is-deleted" : ""));
  node.dataset.id = m.id;
  node.appendChild(headOf(m));
  var quoted = m.replyTo && messages.get(m.replyTo);
  if (quoted) node.appendChild(el("div", "msg-quote", quoted.fromName + ": " + said(quoted)));
  node.appendChild(bodyOf(m));
  if (m.file && m.content && m.content.f) node.appendChild(fileBlock(m, m.content.f));
  if (!m.deleted) node.append(reactions(m), tools(m));
  return node;
}

// In order by id, whenever its opening finishes.
function place(m) {
  var existing = messages.has(m.id) && list.querySelector('.msg[data-id="' + m.id + '"]');
  messages.set(m.id, m);
  var stick = list.scrollHeight - list.scrollTop - list.clientHeight < 60;
  if (existing) { existing.replaceWith(render(m)); return; }
  var after = Array.prototype.find.call(list.children, function (n) { return Number(n.dataset.id) > m.id; });
  list.insertBefore(render(m), after || null).classList.add("is-new");
  if (stick || m.from === M.me) list.scrollTop = list.scrollHeight;
}

function add(m) {
  return openMessage(m).then(function (content) { m.content = content; place(m); return m; });
}

// A key came late: the messages it seals open now.
function reopen() {
  messages.forEach(function (m) { if (!m.content && !m.deleted) add(m); });
}

function startReply(m) {
  replyTo = m.id;
  replyRow.textContent = "";
  replyRow.appendChild(el("span", "", "Replying to " + m.fromName));
  var cancel = el("button", "link", "Cancel");
  cancel.type = "button";
  cancel.addEventListener("click", function () { replyTo = null; replyRow.hidden = true; });
  replyRow.appendChild(cancel);
  replyRow.hidden = false;
  text.focus();
}

function recipients() {
  var chosen = toSelect.value || "everyone";
  toSelect.textContent = "";
  var mode = state("chat") || "all";
  var options = [["everyone", "Everyone"], ["hosts", "Hosts and co-hosts"]];
  everyone().forEach(function (p) {
    if (p.identity !== M.me && (mode === "all" || isHost())) options.push([p.identity, displayName(p)]);
  });
  options.forEach(function (o) {
    var opt = el("option", "", o[1]);
    opt.value = o[0];
    toSelect.appendChild(opt);
  });
  toSelect.value = options.some(function (o) { return o[0] === chosen; }) ? chosen : "everyone";
}

function permission() {
  var mode = state("chat") || "all";
  var blocked = !isHost() && mode === "none";
  text.disabled = sendBtn.disabled = attachBtn.disabled = blocked;
  off.hidden = !blocked && mode !== "host";
  off.textContent = blocked ? "The host has turned chat off." : "You can message the hosts only.";
  if (!isHost() && mode === "host") toSelect.value = "hosts";
  attachBtn.hidden = !isHost() && state("file_transfer") === false;
}

compose.addEventListener("submit", function (e) {
  e.preventDefault();
  var body = text.value.trim();
  if (!body) return;
  // Characters, as the desktop app counts them: an emoji is one.
  if (Array.from(body).length > 4000) { toast("Messages are limited to 4000 characters.", null, null, true); return; }
  var to = toSelect.value;
  sealMessage(to, { t: body }).then(function (sealed) {
    return post("chat", { body: sealed, to: to, replyTo: replyTo });
  }).then(function (r) {
    text.value = "";
    replyTo = null;
    replyRow.hidden = true;
    add(r.message);
  }).catch(toastError);
});
text.addEventListener("keydown", function (e) {
  if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); compose.requestSubmit(); }
});
attachBtn.addEventListener("click", function () { file.click(); });
file.addEventListener("change", function () { if (file.files[0]) sendFile(file.files[0]); });

function sendFile(f) {
  var to = toSelect.value;
  var form = new FormData();
  form.append("to", to);
  sealFile(f).then(function (sealed) {
    form.append("file", sealed.blob, "sealed");
    return sealMessage(to, { t: "", f: sealed.info });
  }).then(function (body) {
    form.append("body", body);
    return fetch(url("chat/file"), { method: "POST", body: form, headers: { "X-CSRF": document.querySelector('meta[name="csrf"]').content } });
  })
    .then(function (r) { return r.json().then(function (d) { if (!r.ok) throw new Error(d.error || "The file did not send."); return d; }); })
    .then(function (d) { add(d.message); file.value = ""; })
    .catch(toastError);
}

function arrived(data) {
  var fresh = !messages.has(data.message.id);
  add(data.message).then(function (m) { if (fresh) heard(m, data.type); });
}

function heard(m, type) {
  if (m.from === M.me || type !== "chat") return;
  if (pref("chat_sound")) chime();
  if (M.panel !== "chat") {
    unread += 1;
    badge(document.getElementById("btn-chat"), unread);
    toast(m.fromName + ": " + said(m).slice(0, 80), "Open", function () { openPanel("chat"); });
  }
}

function loadHistory() {
  messages.clear();
  list.textContent = "";
  fetchJson("chat").then(function (r) { r.messages.forEach(add); }).catch(function () {});
}

on("chat", arrived);
on("e2ee-key", reopen);
on("connected", loadHistory);
on("panel", function (name) {
  if (name !== "chat") return;
  unread = 0;
  badge(document.getElementById("btn-chat"), 0);
  recipients();
  permission();
  list.scrollTop = list.scrollHeight;
  if (!window.matchMedia("(hover: none)").matches) text.focus();
});
on("meta", permission);
on("joined", recipients);
on("left", recipients);
on("chat-to", function (identity) {
  openPanel("chat");
  toSelect.value = identity;
});

