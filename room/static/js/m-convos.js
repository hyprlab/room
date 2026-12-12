/* Conversations, as the desktop app's (convos.rs): over the messages a row
 * of circles, Everyone first, then the hosts once anyone has written to
 * them, then each person there's a private chat with, each with what's
 * unread in it. A private chat someone else starts joins the row with its
 * first message. The circle chosen decides which messages show and whom
 * the next one goes to; the line under the row says who can read them. */
import { M, emit, el, icon, everyone, displayName, isHost, state, hue, initials } from "./m-core.js";
import { menuAt, head, closePop } from "./m-ui.js";

export var EVERYONE = "everyone";
export var HOSTS = "hosts";

// What the chat holds, shared by its modules: every message by id, the
// conversation written in, those opened with nothing said yet, what's
// unread in each, and the message being answered.
export var chat = { messages: new Map(), talkingTo: EVERYONE, started: [], unread: {}, replyTo: null };

function isPrivate(key) { return key !== EVERYONE && key !== HOSTS; }

// The conversation a message is part of: everyone's, the hosts', or the
// private one with the other person, named by their identity.
export function convoOf(m) {
  if (m.to === EVERYONE || m.to === HOSTS) return m.to;
  return m.from === M.me ? m.to : m.from;
}

export function sorted() {
  return Array.from(chat.messages.values()).sort(function (a, b) { return a.id - b.id; });
}

// Everyone first, then the conversations in the order they began: from the
// messages, then those opened with nothing said yet; each private one named
// as its person is called now.
export function convos() {
  var all = [{ key: EVERYONE, name: "Everyone" }];
  var fromMessages = sorted().map(function (m) {
    var key = convoOf(m);
    var name = key === HOSTS ? "Hosts" : m.from === M.me ? m.toName : m.fromName;
    return { key: key, name: name };
  });
  fromMessages.concat(chat.started).forEach(function (c) {
    if (!all.some(function (a) { return a.key === c.key; })) all.push({ key: c.key, name: c.name });
  });
  all.forEach(function (c) {
    var person = isPrivate(c.key) && everyone().find(function (p) { return p.identity === c.key; });
    if (person) c.name = displayName(person);
  });
  return all;
}

export function current() {
  var all = convos();
  return all.find(function (c) { return c.key === chat.talkingTo; }) || all[0];
}

// Shows the conversation `key` (opening it when new) and writes in it.
export function openConvo(key, name) {
  if (!convos().some(function (c) { return c.key === key; })) chat.started.push({ key: key, name: name || key });
  if (chat.talkingTo !== key) chat.replyTo = null;
  chat.talkingTo = key;
  delete chat.unread[key];
  emit("convo", key);
}

export function unreadTotal() {
  return Object.keys(chat.unread).reduce(function (n, k) { return n + chat.unread[k]; }, 0);
}

// Whether I may write to `to`, as the server decides it (chat.py).
export function maySend(to) {
  var mode = state("chat") || "all";
  if (isHost()) return true;
  if (mode === "none") return false;
  if (to === HOSTS) return true;
  if (mode === "host") return false;
  if (mode === "public") return to === EVERYONE;
  return true;
}

// Why the message box is closed in this conversation, when it is.
export function closedBecause(c) {
  var mode = state("chat") || "all";
  if (!maySend(c.key)) {
    if (mode === "none") return "The host has turned chat off.";
    return mode === "host" ? "The host allows chat with the hosts only." : "The host allows messages to everyone only.";
  }
  var gone = isPrivate(c.key) && !everyone().some(function (p) { return p.identity === c.key; });
  return gone ? c.name + " has left the meeting." : "";
}

export function placeholder(c) {
  if (c.key === EVERYONE) return "Message everyone";
  return c.key === HOSTS ? "Message the hosts" : "Message " + c.name + " privately";
}

// A round face: a glyph for Everyone and the hosts, else initials.
export function face(c, size) {
  var f = el("span", "convo-face");
  f.style.setProperty("--size", size + "px");
  if (c.key === EVERYONE || c.key === HOSTS) f.appendChild(icon(c.key === EVERYONE ? "people" : "crown"));
  else {
    f.textContent = initials(c.name);
    f.style.background = hue(c.name);
    f.classList.add("is-person");
  }
  return f;
}

function said(c) {
  if (c.key === EVERYONE) return "Everyone in the meeting";
  return c.key === HOSTS ? "The hosts and co-hosts" : "Private chat with " + c.name;
}

function circle(c) {
  var chosen = c.key === chat.talkingTo;
  var b = el("button", "convo" + (chosen ? " is-on" : ""));
  b.type = "button";
  b.title = said(c);
  b.setAttribute("aria-pressed", String(chosen));
  var ring = el("span", "convo-ring");
  ring.appendChild(face(c, 38));
  if (isPrivate(c.key)) ring.appendChild(el("span", "convo-lock")).appendChild(icon("lock"));
  if (chat.unread[c.key]) ring.appendChild(el("span", "count", String(chat.unread[c.key])));
  b.append(ring, el("span", "convo-name", c.name.split(/\s+/)[0]));
  b.addEventListener("click", function () { openConvo(c.key, c.name); });
  return b;
}

// The people I may start a private chat with, and the hosts.
function choices() {
  var open = convos();
  var list = everyone().filter(function (p) { return p.identity !== M.me && maySend(p.identity); })
    .map(function (p) { return { key: p.identity, name: displayName(p) }; })
    .sort(function (a, b) { return a.name.toLowerCase().localeCompare(b.name.toLowerCase()); });
  if (maySend(HOSTS)) list.unshift({ key: HOSTS, name: "Hosts" });
  return list.filter(function (c) { return !open.some(function (o) { return o.key === c.key; }); });
}

function newChatMenu(anchor) {
  menuAt(anchor, function (pop) {
    pop.classList.add("new-chat");
    pop.appendChild(head("New private chat"));
    var list = choices();
    if (!list.length) pop.appendChild(el("p", "pop-none", "Everyone here has a chat open already."));
    list.forEach(function (c) {
      var row = el("button", "menuopt");
      row.type = "button";
      row.append(face(c, 26), el("span", "", c.name));
      row.addEventListener("click", function () { closePop(); emit("chat-private", c); });
      pop.appendChild(row);
    });
  });
}

function audience(c) {
  var line = el("p", "convo-audience");
  var text = c.key === EVERYONE ? "Everyone in the meeting sees these messages."
    : c.key === HOSTS ? "Only the hosts and co-hosts see these, and whoever wrote to them."
      : "Private: only you and " + c.name + " see these messages.";
  line.append(icon(c.key === EVERYONE ? "people" : "lock"), el("span", "", text));
  return line;
}

// The row of conversations over the messages, and who reads them, into `box`.
export function drawRow(box) {
  box.textContent = "";
  var row = el("div", "convos");
  var all = convos();
  all.forEach(function (c) { row.appendChild(circle(c)); });
  if (choices().length || all.length > 1) {
    var add = el("button", "convo convo-new");
    add.type = "button";
    add.title = "New private chat";
    add.setAttribute("aria-label", "New private chat");
    add.appendChild(el("span", "convo-plus")).appendChild(icon("plus"));
    add.addEventListener("click", function (e) { e.stopPropagation(); newChatMenu(add); });
    row.appendChild(add);
  }
  box.append(row, audience(current()));
}
