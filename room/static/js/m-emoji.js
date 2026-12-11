/* The emoji picker, as the desktop app's (picker.rs): every emoji in
 * Unicode's groups (static/emoji.txt, the app's own list), a tab for each
 * group and a search by name, for a reaction on a chat message or for the
 * message being written. The list loads the first time it opens. */
import { el } from "./m-core.js";
import { menuAt, closePop } from "./m-ui.js";

var GROUPS = [
  ["Smileys & Emotion", "😀"], ["People & Body", "👋"], ["Animals & Nature", "🐻"],
  ["Food & Drink", "🍔"], ["Travel & Places", "✈️"], ["Activities", "⚽"],
  ["Objects", "💡"], ["Symbols", "❤️"], ["Flags", "🏁"],
];
var loaded = null;

function load() {
  loaded = loaded || fetch("/static/emoji.txt").then(function (r) { return r.text(); }).then(function (text) {
    return text.split("\n").filter(Boolean).map(function (line) {
      var parts = line.split("\t");
      return { group: parts[0], emoji: parts[1], name: parts[2] };
    });
  });
  return loaded;
}

function cell(e, pick) {
  var b = el("button", "emoji-cell", e.emoji);
  b.type = "button";
  b.title = e.name;
  b.addEventListener("click", function (ev) { ev.stopPropagation(); pick(e.emoji); });
  return b;
}

// The emoji matching `query`, by group with headings, or the matches alone.
function fill(list, all, query, pick) {
  list.textContent = "";
  var q = query.trim().toLowerCase();
  var found = all.filter(function (e) { return !q || e.name.indexOf(q) !== -1; });
  if (!found.length) { list.appendChild(el("p", "emoji-none", "No emoji found")); return; }
  var grid = function () { return list.appendChild(el("div", "emoji-grid")); };
  if (q) { var g = grid(); found.forEach(function (e) { g.appendChild(cell(e, pick)); }); return; }
  GROUPS.forEach(function (group) {
    list.appendChild(el("p", "emoji-head", group[0])).id = "emoji-" + GROUPS.indexOf(group);
    var box = grid();
    found.filter(function (e) { return e.group === group[0]; }).forEach(function (e) { box.appendChild(cell(e, pick)); });
  });
}

function tabs(list) {
  var row = el("div", "emoji-tabs");
  GROUPS.forEach(function (group, i) {
    var b = el("button", "", group[1]);
    b.type = "button";
    b.title = group[0];
    b.addEventListener("click", function (ev) {
      ev.stopPropagation();
      var at = list.querySelector("#emoji-" + i);
      if (at) list.scrollTop = at.offsetTop - list.offsetTop;
    });
    row.appendChild(b);
  });
  return row;
}

// Opens the picker beside `anchor` (an element, or a place as menuAt
// takes it); `pick(emoji)` gets the one chosen, and the picker closes.
export function openPicker(anchor, pick) {
  return load().then(function (all) {
    var pop = menuAt(anchor, function (pop) {
      pop.classList.add("emoji-picker");
      var search = el("input", "panel-search");
      search.type = "search";
      search.placeholder = "Search emoji";
      search.setAttribute("aria-label", "Search emoji");
      var list = el("div", "emoji-list");
      var row = tabs(list);
      var chosen = function (emoji) { closePop(); pick(emoji); };
      search.addEventListener("input", function () {
        row.hidden = !!search.value.trim();
        fill(list, all, search.value, chosen);
      });
      search.addEventListener("click", function (ev) { ev.stopPropagation(); });
      fill(list, all, "", chosen);
      pop.append(search, row, list);
    });
    if (pop) pop.querySelector("input").focus();
  });
}
