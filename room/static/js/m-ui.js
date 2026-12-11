/* The meeting window's furniture: the side panel (one section at a time),
 * popovers above the toolbar, floating menus for a person, and a confirm
 * dialog. Modules fill them; this module opens, places and closes them. */
import { M, el, icon, emit, on } from "./m-core.js";
import { openDialog, closeDialog } from "./dialogs.js";

var panel = document.getElementById("panel");
var TITLES = { people: "Participants", chat: "Chat", polls: "Polls", rooms: "Breakout rooms", transcript: "Transcript" };

var tabs = document.getElementById("panel-tabs");
// The last of Chat and Participants shown, which the Sidebar opens on.
var lastTab = "chat";

// In a theater's full screen the sidebar floats over the film (m-cinema.js):
// it stays open there, and is pinned out or let slide away.
function cinema() { return !!(M.cinema && M.cinema.on); }

export function openPanel(name) {
  closePop();
  M.panel = name;
  panel.hidden = false;
  var tabbed = name === "chat" || name === "people";
  if (tabbed) lastTab = name;
  tabs.hidden = !tabbed;
  panel.classList.toggle("is-tabbed", tabbed);
  if (tabbed) tabs.querySelector('input[value="' + name + '"]').checked = true;
  document.getElementById("panel-title").textContent = TITLES[name] || name;
  panel.querySelectorAll(".panel-sec").forEach(function (sec) { sec.hidden = sec.dataset.panel !== name; });
  if (cinema()) emit("cinema-pin", true);
  emit("panel", name);
}

export function closePanel() {
  if (cinema()) { emit("cinema-pin", false); return; }
  M.panel = null;
  panel.hidden = true;
  emit("panel", null);
}

// Whether the sidebar is out where it is: open, or in full screen pinned.
export function sidebarOpen() { return cinema() ? M.cinema.pinned : !!M.panel; }

export function togglePanel(name) {
  if (M.panel === name && sidebarOpen()) closePanel();
  else openPanel(name);
}

// The toolbar's Sidebar: opens it where it was last, or puts it away.
export function toggleSidebar() {
  if (sidebarOpen()) closePanel();
  else openPanel(cinema() && M.panel ? M.panel : lastTab);
}

document.getElementById("panel-close").addEventListener("click", closePanel);
tabs.addEventListener("change", function (e) { openPanel(e.target.value); });

// ———— menus ————

// A menu row: item("Mute", fn, {icon, on, disabled, danger}).
export function item(label, fn, opts) {
  opts = opts || {};
  var row = el("button", "menuopt" + (opts.on ? " is-on" : ""));
  row.type = "button";
  row.setAttribute("role", "menuitem");
  if (opts.icon) row.appendChild(icon(opts.icon));
  row.appendChild(el("span", "", label));
  if (opts.on !== undefined) {
    var tick = icon("tick");
    tick.classList.add("tick");
    row.appendChild(tick);
  }
  if (opts.danger) row.style.color = "var(--danger)";
  row.disabled = !!opts.disabled;
  row.addEventListener("click", function (e) {
    e.stopPropagation();
    if (!opts.keepOpen) closePop();
    fn();
  });
  return row;
}

export function head(text) { return el("p", "pop-head", text); }
export function sep() { return el("div", "pop-sep"); }

var openPopEl = null;
var openAnchor = null;

export function closePop() {
  if (!openPopEl) return;
  if (openPopEl.classList.contains("ctx")) openPopEl.remove();
  else openPopEl.hidden = true;
  if (openAnchor) openAnchor.setAttribute("aria-expanded", "false");
  openPopEl = openAnchor = null;
}

function placeAbove(pop, anchor) {
  if (window.matchMedia("(max-width: 760px)").matches) { pop.style.left = ""; return; }
  var bar = document.getElementById("bar").getBoundingClientRect();
  var a = anchor.getBoundingClientRect();
  var left = Math.min(Math.max(8, a.left + a.width / 2 - pop.offsetWidth / 2 - bar.left), bar.width - pop.offsetWidth - 8);
  pop.style.left = left + "px";
}

// A toolbar popover: build(pop) fills it each time it opens.
export function togglePop(id, anchor, build) {
  var pop = document.getElementById(id);
  if (openPopEl === pop) { closePop(); return; }
  closePop();
  pop.textContent = "";
  build(pop);
  pop.hidden = false;
  placeAbove(pop, anchor);
  anchor.setAttribute("aria-expanded", "true");
  openPopEl = pop;
  openAnchor = anchor;
}

// Where a right-click was, as a rectangle menuAt can open at; the
// browser's own menu and the menus of what is underneath stay shut.
export function pointAt(e) {
  e.preventDefault();
  e.stopPropagation();
  return { left: e.clientX, top: e.clientY, right: e.clientX, bottom: e.clientY };
}

// Below the anchor and flush with its right edge (a "..."), or from a
// point to the lower right (a right-click); above or left when no room.
function placeAt(pop, a, point) {
  var gap = point ? 0 : 6;
  var top = a.bottom + gap;
  if (top + pop.offsetHeight > window.innerHeight - 8) top = Math.max(8, a.top - pop.offsetHeight - gap);
  var left = point ? a.left : a.right - pop.offsetWidth;
  if (point && left + pop.offsetWidth > window.innerWidth - 8) left = a.left - pop.offsetWidth;
  pop.style.top = top + "px";
  pop.style.left = Math.max(8, Math.min(left, window.innerWidth - pop.offsetWidth - 8)) + "px";
}

// A floating menu beside an element (a tile's or a person's "..."), or at
// a place on the screen ({left, top, right, bottom}, as pointAt() makes).
export function menuAt(anchor, build) {
  closePop();
  var pop = el("div", "menupop ctx");
  pop.setAttribute("role", "menu");
  build(pop);
  if (!pop.children.length) return;
  document.getElementById("mtg").appendChild(pop);
  var element = anchor instanceof Element ? anchor : null;
  placeAt(pop, element ? element.getBoundingClientRect() : anchor, !element);
  if (element) element.setAttribute("aria-expanded", "true");
  openPopEl = pop;
  openAnchor = element;
  return pop;
}

document.addEventListener("click", function (e) {
  if (openPopEl && !openPopEl.contains(e.target) && !(openAnchor && openAnchor.contains(e.target))) closePop();
});
document.addEventListener("contextmenu", function (e) { if (openPopEl && !openPopEl.contains(e.target)) closePop(); });
document.addEventListener("keydown", function (e) { if (e.key === "Escape") closePop(); });
on("gone", function () { closePop(); closePanel(); });

// ———— confirm ————

export function confirmBox(title, text, yesLabel) {
  var dialog = document.getElementById("dlg-confirm");
  document.getElementById("confirm-title").textContent = title;
  document.getElementById("confirm-text").textContent = text || "";
  document.getElementById("confirm-yes").textContent = yesLabel || "OK";
  return new Promise(function (resolve) {
    function done(answer) {
      yes.removeEventListener("click", onYes);
      no.removeEventListener("click", onNo);
      dialog.removeEventListener("close", onNo);
      if (dialog.open) closeDialog(dialog);
      resolve(answer);
    }
    function onYes() { done(true); }
    function onNo() { done(false); }
    var yes = document.getElementById("confirm-yes");
    var no = document.getElementById("confirm-no");
    yes.addEventListener("click", onYes);
    no.addEventListener("click", onNo);
    dialog.addEventListener("close", onNo);
    openDialog("dlg-confirm");
  });
}

// A banner across the top of the stage, with optional buttons.
export function banner(text, actions, ms) {
  var box = document.getElementById("banner");
  box.textContent = "";
  box.appendChild(el("span", "", text));
  (actions || []).forEach(function (a) {
    var b = el("button", "btn btn--xs " + (a.primary ? "btn--primary" : "btn--ghost"), a.label);
    b.type = "button";
    b.addEventListener("click", function () { box.hidden = true; a.fn(); });
    box.appendChild(b);
  });
  box.hidden = false;
  clearTimeout(box._timer);
  if (ms !== 0) box._timer = setTimeout(function () { box.hidden = true; }, ms || 6000);
}
