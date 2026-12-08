/* The transcript panel: what has been said with captions on since I joined,
 * kept on this computer only (meetings are end-to-end encrypted), with a
 * search and a download. */
import { M, on, el } from "./m-core.js";
import { saveBlob } from "./dom.js";

var sec = document.getElementById("sec-transcript");
var search = el("input", "panel-search");
search.placeholder = "Search the transcript";
search.setAttribute("aria-label", "Search the transcript");
var searchRow = el("div", "panel-search-row");
searchRow.appendChild(search);
var list = el("div", "panel-scroll transcript-list");
var foot = el("div", "panel-foot");
var save = el("button", "btn btn--ghost", "Save transcript");
save.type = "button";
foot.appendChild(save);
sec.append(searchRow, list, foot);

var lines = [];   // {name, text, at}

function matches(line) {
  var q = search.value.trim().toLowerCase();
  return !q || (line.name + " " + line.text).toLowerCase().indexOf(q) !== -1;
}

function row(line) {
  var node = el("div", "transcript-line");
  var when = new Date(line.at);
  var head = el("div", "msg-head");
  head.append(el("span", "msg-from", line.name),
    el("span", "", when.toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" })));
  node.append(head, el("div", "msg-body", line.text));
  return node;
}

function draw() {
  if (M.panel !== "transcript") return;
  var stick = list.scrollHeight - list.scrollTop - list.clientHeight < 60;
  list.textContent = "";
  var shown = lines.filter(matches);
  shown.forEach(function (line) { list.appendChild(row(line)); });
  if (!shown.length) {
    list.appendChild(el("p", "panel-empty", lines.length ? "Nothing matches."
      : "Nothing yet. Turn on captions to start the transcript."));
  }
  if (stick) list.scrollTop = list.scrollHeight;
}

// A finished line, from me or from someone else's captions.
export function addLine(name, text) {
  lines.push({ name: name, text: text, at: new Date().toISOString() });
  draw();
}

save.addEventListener("click", function () {
  var text = lines.map(function (l) {
    return new Date(l.at).toLocaleTimeString() + " " + l.name + ": " + l.text;
  }).join("\n") + "\n";
  saveBlob(new Blob([text], { type: "text/plain" }), "transcript-" + M.cfg.code + ".txt");
});
search.addEventListener("input", draw);

on("panel", function (name) { if (name === "transcript") draw(); });
