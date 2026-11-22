/* The host's breakout rooms panel: create the rooms, see and change who
 * goes where, name them, set the options, open and close them, visit one,
 * and broadcast a message to all of them. */
import { el, post, isHost } from "./m-core.js";
import { openDialog, closeDialog, onOpen } from "./dialogs.js";
import { plan, myRoom, nameOf, guests, secondsLeft, clock, goTo, small } from "./m-rooms-base.js";
import { confirmBox } from "./m-ui.js";
import { toast, toastError } from "./toast.js";

export function hostOp(body) {
  return post("breakouts", body).catch(toastError);
}

function moveSelect(identity, current, rooms) {
  var select = el("select");
  select.setAttribute("aria-label", "Room for " + nameOf(identity));
  var none = el("option", "", current ? "Unassigned" : "Assign to…");
  none.value = "";
  select.appendChild(none);
  rooms.forEach(function (r) {
    var opt = el("option", "", r.name);
    opt.value = String(r.id);
    select.appendChild(opt);
  });
  select.value = current ? String(current) : "";
  select.addEventListener("change", function () {
    hostOp({ op: "assign", target: identity, room: select.value ? parseInt(select.value, 10) : null });
  });
  return select;
}

function personRow(identity, current, rooms) {
  var row = el("div", "person");
  var meta = el("div", "person-meta");
  meta.appendChild(el("span", "person-name", nameOf(identity)));
  row.append(meta, moveSelect(identity, current, rooms));
  return row;
}

function roomCard(p, room) {
  var card = el("div", "card-lite room-card");
  var head = el("div", "room-card-head");
  var name = el("input", "room-name");
  name.value = room.name;
  name.maxLength = 60;
  name.setAttribute("aria-label", "Room name");
  name.addEventListener("change", function () { hostOp({ op: "rename", room: room.id, name: name.value }); });
  var people = Object.keys(p.assign || {}).filter(function (id) { return p.assign[id] === room.id; });
  head.append(name, el("span", "chip chip--muted", String(people.length)));
  card.appendChild(head);
  people.forEach(function (id) { card.appendChild(personRow(id, room.id, p.rooms)); });
  if (!people.length) card.appendChild(el("p", "hint", "No one assigned yet."));
  var tools = el("div", "row-actions");
  if (p.open) tools.appendChild(small((myRoom() || {}).id === room.id ? "You are here" : "Join", "btn--ghost", function () { goTo(room.id); }));
  else tools.appendChild(small("Delete room", "btn--ghost", function () { hostOp({ op: "delete_room", room: room.id }); }));
  card.appendChild(tools);
  return card;
}

function unassigned(p) {
  var left = guests().filter(function (g) { return !(p.assign || {})[g.identity]; });
  if (!left.length) return null;
  var card = el("div", "card-lite room-card");
  card.appendChild(el("h4", "", "Not assigned (" + left.length + ")"));
  left.forEach(function (g) { card.appendChild(personRow(g.identity, null, p.rooms)); });
  return card;
}

function check(key, label, p) {
  var row = el("label", "check");
  var box = el("input");
  box.type = "checkbox";
  box.checked = !!p[key];
  box.addEventListener("change", function () { var b = { op: "options" }; b[key] = box.checked; hostOp(b); });
  row.append(box, el("span", "", label));
  return row;
}

function number(key, label, p) {
  var row = el("label", "room-num");
  var input = el("input");
  input.type = "number";
  input.min = "0";
  input.max = key === "minutes" ? "1440" : "600";
  input.value = String(p[key] || 0);
  input.addEventListener("change", function () { var b = { op: "options" }; b[key] = parseInt(input.value, 10) || 0; hostOp(b); });
  row.append(el("span", "", label), input);
  return row;
}

var optionsOpen = false;   // kept across redraws, which every change causes

function options(p) {
  var box = el("details", "card-lite room-options");
  box.open = optionsOpen;
  box.addEventListener("toggle", function () { optionsOpen = box.open; });
  box.appendChild(el("summary", "", "Options"));
  box.append(check("allow_choose", "Let participants choose a room", p),
    check("allow_return", "Let participants return to the main room", p),
    check("auto_move", "Move participants into their rooms automatically", p),
    number("minutes", "Close rooms after (minutes, 0 for no limit)", p),
    number("countdown", "Countdown when closing (seconds)", p));
  return box;
}

function broadcast() {
  var form = el("form", "room-broadcast");
  var text = el("input");
  text.placeholder = "Message to every room";
  text.maxLength = 500;
  text.setAttribute("aria-label", "Message to every room");
  var send = el("button", "btn btn--xs btn--ghost", "Broadcast");
  send.type = "submit";
  form.append(text, send);
  form.addEventListener("submit", function (e) {
    e.preventDefault();
    if (!text.value.trim()) return;
    hostOp({ op: "broadcast", text: text.value.trim() }).then(function () { text.value = ""; toast("Sent to every room"); });
  });
  return form;
}

function status(p) {
  var line = el("p", "room-status");
  var left = secondsLeft();
  line.textContent = p.open ? "Rooms are open" + (left !== null ? ", closing in " + clock(left) : "") : "Rooms are not open yet";
  line.dataset.timer = left !== null ? "1" : "";
  return line;
}

function footer(foot, p) {
  if (p.open) foot.appendChild(small("Close all rooms", "btn--danger", function () { hostOp({ op: "close" }); }));
  else foot.appendChild(small("Open all rooms", "btn--primary", function () { hostOp({ op: "open" }); }));
  foot.appendChild(small("Add a room", "btn--ghost", function () { hostOp({ op: "add" }); }));
  if (!p.open) {
    foot.appendChild(small("Recreate", "btn--ghost", function () {
      confirmBox("Start over?", "The rooms and who goes where will be cleared.", "Recreate")
        .then(function (yes) { if (yes) hostOp({ op: "recreate" }); });
    }));
  }
  if (myRoom()) foot.appendChild(small("Return to main room", "btn--ghost", function () { goTo(null); }));
}

export function drawHost(scroll, foot) {
  var p = plan();
  if (!p) {
    scroll.appendChild(el("p", "panel-empty", "Split the meeting into smaller groups, then bring everyone back."));
    foot.appendChild(small("Create breakout rooms", "btn--primary", function () { openDialog("dlg-rooms-new"); }));
    return;
  }
  scroll.appendChild(status(p));
  p.rooms.forEach(function (room) { scroll.appendChild(roomCard(p, room)); });
  var rest = unassigned(p);
  if (rest) scroll.appendChild(rest);
  scroll.append(options(p), broadcast());
  footer(foot, p);
}

// ———— the Create dialog ————

var form = document.getElementById("rooms-new-form");

function perRoom() {
  var count = Math.max(1, parseInt(document.getElementById("rooms-count").value, 10) || 1);
  var n = guests().length / count;
  document.getElementById("rooms-per").textContent = "About " + (Math.round(n * 10) / 10) +
    (n === 1 ? " person" : " people") + " per room.";
}

onOpen("dlg-rooms-new", perRoom);
document.getElementById("rooms-count").addEventListener("input", perRoom);
form.addEventListener("submit", function (e) {
  e.preventDefault();
  if (!isHost()) return;
  var mode = form.querySelector('input[name="rooms-mode"]:checked').value;
  hostOp({ op: "create", count: parseInt(document.getElementById("rooms-count").value, 10) || 2, mode: mode })
    .then(function () { closeDialog(document.getElementById("dlg-rooms-new")); });
});
