/* The participants panel: the waiting room for hosts (admit one, admit
 * all, turn away), then everyone in the meeting with their microphone,
 * camera and raised hand, a search, and the footer actions. */
import { M, on, emit, act, el, icon, everyone, isHost, roleOf, displayName, initials, hue } from "./m-core.js";
import { isMuted, hasVideo } from "./m-tiles.js";
import { personMenu } from "./m-person.js";
import { openPanel, menuAt, pointAt, head, item } from "./m-ui.js";
import { openDialog } from "./dialogs.js";
import { hostMenu, muteAll } from "./m-host.js";
import { toast, toastError } from "./toast.js";

var sec = document.getElementById("sec-people");
var waiting = [];
var query = "";
var queued = false;

var search = el("input", "panel-search");
search.placeholder = "Find a participant";
search.setAttribute("aria-label", "Find a participant");
var scroll = el("div", "panel-scroll");
var foot = el("div", "panel-foot");
sec.append(scroll, foot);
var searchRow = el("div", "panel-search-row");
searchRow.appendChild(search);
scroll.before(searchRow);
search.addEventListener("input", function () { query = search.value.trim().toLowerCase(); draw(); });

// Initials on the name's own color, as the desktop app draws them.
function avatar(p, name) {
  var a = el("span", "avatar", initials(name));
  a.style.background = hue(name);
  var picture = p && (p.attributes || {}).avatar;
  if (picture) { a.textContent = ""; a.style.backgroundImage = "url(" + JSON.stringify(picture) + ")"; }
  return a;
}

function sub(p) {
  var role = roleOf(p.identity);
  var parts = [];
  if (role === "host") parts.push("Host");
  if (role === "cohost") parts.push("Co-host");
  if (p.identity === M.me) parts.push("me");
  return parts.length ? "(" + parts.join(", ") + ")" : "";
}

function row(p) {
  var name = displayName(p);
  var li = el("div", "person");
  var meta = el("div", "person-meta");
  meta.append(el("span", "person-name", name), el("span", "person-sub", sub(p)));
  var icons = el("div", "person-icons");
  if ((p.attributes || {}).hand) icons.appendChild(el("span", "person-hand", "✋"));
  var mic = icon(isMuted(p) ? "mic-off" : "mic");
  mic.classList.toggle("is-off", isMuted(p));
  var cam = icon(hasVideo(p) ? "video" : "video-off");
  cam.classList.toggle("is-off", !hasVideo(p));
  icons.append(mic, cam);
  var more = el("button", "menubtn-mini");
  more.type = "button";
  more.setAttribute("aria-label", "More for " + name);
  more.appendChild(icon("more"));
  more.addEventListener("click", function (e) { e.stopPropagation(); personMenu(p.identity, more); });
  li.append(avatar(p, name), meta, icons, more);
  li.addEventListener("contextmenu", function (e) { personMenu(p.identity, pointAt(e)); });
  return li;
}

// Me first, then hosts, raised hands by when they went up, unmuted, the rest by name.
function sorted() {
  function weight(p) {
    if (p.identity === M.me) return 0;
    if (isHost(p.identity)) return 1;
    if ((p.attributes || {}).hand) return 2;
    return isMuted(p) ? 4 : 3;
  }
  return everyone().filter(function (p) { return displayName(p).toLowerCase().indexOf(query) !== -1; })
    .sort(function (a, b) {
      return weight(a) - weight(b) || String((a.attributes || {}).hand).localeCompare(String((b.attributes || {}).hand)) ||
        displayName(a).localeCompare(displayName(b));
    });
}

function waitingRoom() {
  if (!isHost() || !waiting.length) return;
  var label = el("div", "panel-label");
  label.appendChild(el("span", "", "Waiting room (" + waiting.length + ")"));
  var all = el("button", "btn btn--primary btn--xs", "Admit all");
  all.addEventListener("click", function () { admit({ all: true }); });
  label.appendChild(all);
  scroll.appendChild(label);
  waiting.forEach(function (w) {
    var li = el("div", "person");
    var meta = el("div", "person-meta");
    meta.appendChild(el("span", "person-name", w.name));
    var yes = el("button", "btn btn--primary btn--xs", "Admit");
    yes.addEventListener("click", function () { admit({ target: w.identity }); });
    var no = el("button", "btn btn--ghost btn--xs", "Remove");
    no.addEventListener("click", function () { deny(w.identity); });
    var actions = el("div", "person-actions");
    actions.append(yes, no);
    li.append(avatar(null, w.name), meta, actions);
    li.addEventListener("contextmenu", function (e) { menuAt(pointAt(e), function (pop) { waitingMenu(pop, w); }); });
    scroll.appendChild(li);
  });
}

function admit(body) { act("admit", body).then(refreshWaiting, toastError); }
function deny(identity) { act("deny", { target: identity }).then(refreshWaiting, toastError); }

// Someone waiting, right-clicked: let them in or turn them away.
function waitingMenu(pop, w) {
  pop.appendChild(head(w.name));
  pop.appendChild(item("Admit", function () { admit({ target: w.identity }); }));
  pop.appendChild(item("Remove", function () { deny(w.identity); }, { danger: true }));
}

function footer() {
  foot.textContent = "";
  var invite = el("button", "btn btn--ghost", "Invite");
  invite.addEventListener("click", function () { openDialog("dlg-info"); });
  foot.appendChild(invite);
  if (isHost()) {
    var mute = el("button", "btn btn--ghost", "Mute all");
    mute.addEventListener("click", muteAll);
    var more = el("button", "btn btn--ghost", "More");
    more.addEventListener("click", function (e) { e.stopPropagation(); menuAt(more, hostMenu); });
    foot.append(mute, more);
  } else {
    var hand = el("button", "btn btn--ghost", "Raise hand");
    hand.addEventListener("click", function () { emit("hand-toggle"); });
    foot.appendChild(hand);
  }
}

export function draw() {
  queued = false;
  if (M.panel !== "people" || !M.room) return;
  scroll.textContent = "";
  waitingRoom();
  var people = sorted();
  var label = el("div", "panel-label");
  label.appendChild(el("span", "", "In the meeting (" + everyone().length + ")"));
  scroll.appendChild(label);
  people.forEach(function (p) { scroll.appendChild(row(p)); });
  if (!people.length) scroll.appendChild(el("p", "panel-empty", "No one matches."));
  footer();
}

function schedule() {
  if (queued) return;
  queued = true;
  setTimeout(draw, 150);
}

export function refreshWaiting() {
  if (!isHost()) { waiting = []; return Promise.resolve(); }
  return act("waiting").then(function (r) {
    var before = waiting.length;
    waiting = r.waiting || [];
    if (waiting.length > before) {
      var newest = waiting[waiting.length - 1];
      toast(newest.name + " is in the waiting room", "Admit", function () { admit({ target: newest.identity }); });
    }
    emit("waiting-count", waiting.length);
    draw();
  }).catch(function () {});
}

["joined", "left", "track", "person", "meta", "panel", "connected"].forEach(function (name) { on(name, schedule); });
on("waiting-changed", refreshWaiting);
on("connected", refreshWaiting);
on("meta", function () { if (isHost() && !waiting.length) refreshWaiting(); });
on("open-people", function () { openPanel("people"); });

