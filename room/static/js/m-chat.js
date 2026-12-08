/* Meeting chat: to everyone, to the hosts, or privately; files, replies,
 * reactions on a message, deleting, saving the chat, an unread count on the
 * toolbar and a note when a message arrives with the panel closed. */
import { M, on, el, icon, post, fetchJson, url, everyone, displayName, isHost, state } from "./m-core.js";
import { openPanel } from "./m-ui.js";
import { badge } from "./m-toolbar.js";
import { pref } from "./m-prefs.js";
import { toast, toastError } from "./toast.js";
import { chime } from "./m-sound.js";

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
  var save = el("a", "link", "Save chat");
  save.href = url("chat/export");
  to.appendChild(el("span", "mtg-spacer"));
  to.appendChild(save);
  replyRow.hidden = true;
  compose.append(to, replyRow, rowEl, off);
  sec.append(list, compose);
})();

// Text with its web addresses made into links, built node by node.
function linked(textValue) {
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

function fileBlock(f) {
  var a = el("a", "msg-file");
  a.href = f.url;
  if (/^image\//.test(f.mime)) {
    var img = el("img");
    img.src = f.url + "?inline=1";
    img.alt = f.name;
    a.appendChild(img);
  } else {
    a.appendChild(icon("download"));
    a.appendChild(el("span", "", f.name + " (" + Math.max(1, Math.round(f.size / 1024)) + " KB)"));
  }
  return a;
}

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
  var head = el("div", "msg-head");
  var at = new Date(m.at);
  head.append(el("span", "msg-from", m.from === M.me ? "Me" : m.fromName),
    el("span", "msg-to" + (m.to !== "everyone" ? " is-private" : ""), toLabel(m)),
    el("span", "", at.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })));
  node.appendChild(head);
  var quoted = m.replyTo && messages.get(m.replyTo);
  if (quoted) node.appendChild(el("div", "msg-quote", quoted.fromName + ": " + (quoted.body || "file")));
  var body = el("div", "msg-body");
  body.appendChild(m.deleted ? document.createTextNode("Message deleted") : linked(m.body));
  node.appendChild(body);
  if (m.file) node.appendChild(fileBlock(m.file));
  if (!m.deleted) node.append(reactions(m), tools(m));
  return node;
}

function add(m) {
  var existing = messages.has(m.id) && list.querySelector('.msg[data-id="' + m.id + '"]');
  messages.set(m.id, m);
  var stick = list.scrollHeight - list.scrollTop - list.clientHeight < 60;
  if (existing) existing.replaceWith(render(m));
  else list.appendChild(render(m)).classList.add("is-new");
  if (stick || m.from === M.me) list.scrollTop = list.scrollHeight;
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
  post("chat", { body: body, to: toSelect.value, replyTo: replyTo }).then(function (r) {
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
  var form = new FormData();
  form.append("file", f);
  form.append("to", toSelect.value);
  fetch(url("chat/file"), { method: "POST", body: form, headers: { "X-CSRF": document.querySelector('meta[name="csrf"]').content } })
    .then(function (r) { return r.json().then(function (d) { if (!r.ok) throw new Error(d.error || "The file did not send."); return d; }); })
    .then(function (d) { add(d.message); file.value = ""; })
    .catch(toastError);
}

function arrived(data) {
  var m = data.message;
  var fresh = !messages.has(m.id);
  add(m);
  if (!fresh || m.from === M.me || data.type !== "chat") return;
  if (pref("chat_sound")) chime();
  if (M.panel !== "chat") {
    unread += 1;
    badge(document.getElementById("btn-chat"), unread);
    toast(m.fromName + ": " + (m.body || (m.file && m.file.name) || "").slice(0, 80), "Open", function () { openPanel("chat"); });
  }
}

function loadHistory() {
  messages.clear();
  list.textContent = "";
  fetchJson("chat").then(function (r) { r.messages.forEach(add); }).catch(function () {});
}

on("chat", arrived);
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

