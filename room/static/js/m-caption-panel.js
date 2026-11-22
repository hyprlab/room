/* The transcript panel: what has been said with captions on, saved lines
 * first and new ones as they come, with a search and a download. */
import { M, on, el, fetchJson } from "./m-core.js";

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
var loaded = false;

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

function load() {
  return fetchJson("transcript").then(function (r) {
    var live = lines.filter(function (l) { return !l.saved; });
    lines = r.lines.map(function (l) { return { name: l.name, text: l.text, at: l.at, saved: true }; });
    // Lines that arrived as data and are also saved show once.
    var seen = new Set(lines.map(function (l) { return l.name + "\u0000" + l.text; }));
    live.forEach(function (l) { if (!seen.has(l.name + "\u0000" + l.text)) lines.push(l); });
    loaded = true;
    draw();
  }).catch(function () {});
}

save.addEventListener("click", function () {
  var text = lines.map(function (l) {
    return new Date(l.at).toLocaleTimeString() + " " + l.name + ": " + l.text;
  }).join("\n") + "\n";
  var a = el("a");
  a.href = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  a.download = "transcript-" + M.cfg.code + ".txt";
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(function () { URL.revokeObjectURL(a.href); }, 1000);
});
search.addEventListener("input", draw);

on("panel", function (name) {
  if (name !== "transcript") return;
  if (!loaded) load();
  else draw();
});
on("connected", function () { loaded = false; lines = []; });
