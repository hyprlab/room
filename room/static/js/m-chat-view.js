/* How a chat message reads: its text with links, whom it went to, what it
 * says once open (m-seal.js), its sealed file, and the chat saved as text
 * on this computer. */
import { M, el, icon } from "./m-core.js";
import { saveBlob } from "./dom.js";
import { openFile } from "./m-seal.js";
import { toastError } from "./toast.js";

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

export function toLabel(m) {
  if (m.to === "everyone") return "to Everyone";
  if (m.to === "hosts") return "to Hosts";
  return m.to === M.me ? "to You (privately)" : "to " + m.toName + " (privately)";
}

// A sealed file: opened here and saved when clicked.
export function fileBlock(m, f) {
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

export function headOf(m) {
  var head = el("div", "msg-head");
  var at = new Date(m.at);
  head.append(el("span", "msg-from", m.from === M.me ? "Me" : m.fromName),
    el("span", "msg-to" + (m.to !== "everyone" ? " is-private" : ""), toLabel(m)),
    el("span", "", at.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })));
  return head;
}

export function bodyOf(m) {
  var body = el("div", "msg-body" + (!m.deleted && !m.content ? " is-sealed" : ""));
  if (m.deleted) body.textContent = said(m);
  else if (!m.content) body.textContent = "Encrypted message: it was sealed before you joined.";
  else body.appendChild(linked(m.content.t || ""));
  return body;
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
