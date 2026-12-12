/* The buttons of a theater's full screen (m-cinema.js), as the desktop
 * app's: in the sidebar's head, Chat settings (over the film or beside it,
 * and how solid its background) and the button that slides it away or
 * keeps it out; in the top bar, the one that keeps the bars on screen and
 * the View menu's film choices; in the toolbar, Film controls. */
import { M, on, emit, el } from "./m-core.js";
import { local } from "./m-prefs.js";
import { menuAt, head, item, sep, openPanel, closePanel } from "./m-ui.js";
import { keep } from "./m-cinema.js";
import { closeViewMenu } from "./m-stage.js";

var $ = function (id) { return document.getElementById(id); };

function label(btn, text) {
  btn.title = text;
  btn.setAttribute("aria-label", text);
}

// Clear to Solid: how much of the film shows through the chat over it.
function shadeRow(beside) {
  var box = el("div", "look-shade" + (beside ? " is-off" : ""));
  var range = el("input", "look-range");
  range.type = "range";
  range.min = "0.1";
  range.max = "1";
  range.step = "0.05";
  range.value = String(keep.shade());
  range.disabled = beside;
  range.setAttribute("aria-label", "Background");
  range.addEventListener("input", function () { local("theater-chat-shade", range.value); emit("cinema-change"); });
  var row = el("div", "look-row");
  row.append(el("span", "", "Clear"), range, el("span", "", "Solid"));
  box.append(head("Background"), row);
  return box;
}

function lookMenu(anchor) {
  var beside = keep.beside();
  var place = function (text, yes) {
    return item(text, function () {
      local("theater-chat-beside", yes ? "1" : "");
      emit("cinema-pin", true);
    }, { on: beside === yes });
  };
  menuAt(anchor, function (pop) {
    pop.classList.add("look-menu");
    pop.append(head("Chat in full screen"), place("Over the film", false), place("Beside the film", true), sep(), shadeRow(beside));
  });
}

$("panel-look").addEventListener("click", function (e) { e.stopPropagation(); lookMenu($("panel-look")); });
// Pinned, it folds the sidebar away; out only while pointed at, it keeps
// it open over the film.
$("panel-pin").addEventListener("click", function () {
  if (M.cinema.pinned) closePanel();
  else openPanel(M.panel || "chat");
});
$("btn-hold-bars").addEventListener("click", function () {
  local("theater-controls-pinned", keep.held() ? "" : "1");
  emit("cinema-change");
});
$("btn-film").addEventListener("click", function () {
  local("theater-film-controls", keep.film() ? "" : "1");
  emit("cinema-change");
});

// The View menu in full screen: the film, with or without everyone, or
// everyone in Speaker or Gallery in place of it.
document.querySelectorAll(".menuopt[data-show]").forEach(function (b) {
  b.addEventListener("click", function () {
    emit("cinema-show", b.dataset.show);
    closeViewMenu();
  });
});
document.querySelectorAll(".menuopt[data-view]").forEach(function (b) {
  b.addEventListener("click", function () { if (M.cinema.on) emit("cinema-show", "people"); });
});

// What each button says and shows, for the state it is in.
function sync() {
  var c = M.cinema;
  var pin = $("panel-pin");
  pin.classList.toggle("is-off", !c.pinned);
  label(pin, c.pinned ? "Collapse sidebar" : "Keep sidebar open");
  var hold = $("btn-hold-bars");
  hold.classList.toggle("is-off", keep.held());
  label(hold, keep.held() ? "Let the controls hide" : "Keep the controls on screen");
  $("btn-film").hidden = !M.sharing;
  $("btn-film").classList.toggle("is-active", keep.film());
  var full = $("btn-fullscreen");
  label(full, c.on ? "Exit full screen (Esc)" : "Full screen (Alt+F)");
  var film = c.on && c.show !== "people";
  var names = { film: "Film", "film-people": "Film and people", speaker: "Speaker", gallery: "Gallery" };
  $("view-label").textContent = names[film ? c.show : M.view] || "Gallery";
  document.querySelectorAll(".mtg-viewmenu .menuopt[data-show]").forEach(function (b) { b.classList.toggle("is-active", b.dataset.show === c.show); });
  document.querySelectorAll(".mtg-viewmenu .menuopt[data-view]").forEach(function (b) {
    b.classList.toggle("is-active", !film && b.dataset.view === M.view);
  });
}

on("cinema", sync);
on("view", sync);
