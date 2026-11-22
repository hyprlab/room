/* Breakout rooms in the meeting. Hosts run them from the panel
 * (m-rooms-host.js); participants see their room, choose one when allowed,
 * ask for help, leave, and are brought back when the rooms close. The
 * moves themselves are reconnections (m-room.js move()). */
import { M, on, el, post, isHost, roleOf } from "./m-core.js";
import { banner, openPanel } from "./m-ui.js";
import { plan, myRoom, roomById, secondsLeft, clock, goTo, moveNow, small, calmly } from "./m-rooms-base.js";
import { drawHost, hostOp } from "./m-rooms-host.js";
import { toast, toastError } from "./toast.js";

var sec = document.getElementById("sec-rooms");
var scroll = el("div", "panel-scroll");
var foot = el("div", "panel-foot");
sec.append(scroll, foot);
var invited = "";          // the opening I've been told about
var countdown = 0;
var autoClose = 0;

function inRoom(p, room) {
  var card = el("div", "card-lite room-card");
  card.appendChild(el("h4", "", "You are in " + room.name));
  var left = secondsLeft();
  if (left !== null) card.appendChild(el("p", "room-status", "Closing in " + clock(left)));
  var tools = el("div", "row-actions");
  tools.appendChild(small("Ask for help", "btn--ghost", function () {
    post("breakouts/help").then(function () { toast("The host has been asked to join you."); }, toastError);
  }));
  if (p.allow_return) tools.appendChild(small("Leave room", "btn--ghost", function () { goTo(null); }));
  card.appendChild(tools);
  return card;
}

function choices(p) {
  var mine = (p.assign || {})[M.me];
  var box = el("div");
  p.rooms.forEach(function (room) {
    if (!p.allow_choose && room.id !== mine) return;
    var card = el("div", "card-lite room-card room-choice");
    card.appendChild(el("h4", "", room.name + (room.id === mine ? " (yours)" : "")));
    card.appendChild(small("Join", "btn--primary", function () { goTo(room.id); }));
    box.appendChild(card);
  });
  if (!box.children.length) box.appendChild(el("p", "panel-empty", "The host hasn't given you a room yet."));
  return box;
}

function drawGuest() {
  var p = plan();
  if (!p || !p.open) {
    scroll.appendChild(el("p", "panel-empty", "Breakout rooms aren't open."));
    return;
  }
  var room = myRoom();
  scroll.appendChild(room ? inRoom(p, room) : choices(p));
}

function draw() {
  if (M.panel !== "rooms") return;
  scroll.textContent = "";
  foot.textContent = "";
  if (isHost()) drawHost(scroll, foot);
  else drawGuest();
  foot.hidden = !foot.children.length;
}

var redraw = calmly(sec, draw);

// ———— telling participants ————

function shouldInvite(p) {
  return p.open && !isHost() && !myRoom() && invited !== (p.opened_at || "");
}

function invite(p) {
  if (!shouldInvite(p)) return;
  var key = p.opened_at || "";
  var mine = roomById((p.assign || {})[M.me]);
  if (mine && !p.auto_move) {
    invited = key;
    banner("The host invites you to join " + mine.name + ".", [
      { label: "Join", primary: true, fn: function () { goTo(mine.id); } },
      { label: "Later", fn: function () {} }], 0);
  } else if (!mine && p.allow_choose) {
    invited = key;
    banner("Breakout rooms are open.", [{ label: "Choose a room", primary: true, fn: function () { openPanel("rooms"); } }], 0);
  }
}

function closing(data) {
  clearInterval(countdown);
  if (!myRoom()) {
    if (isHost()) toast("Breakout rooms are closing.");
    return;
  }
  var left = Math.max(0, data.seconds || 0);
  function tick() {
    if (left <= 0) {
      clearInterval(countdown);
      document.getElementById("banner").hidden = true;
      moveNow();
      return;
    }
    banner("Breakout rooms close in " + left + (left === 1 ? " second." : " seconds."),
      [{ label: "Return now", primary: true, fn: function () { left = 0; tick(); } }], 0);
    left -= 1;
  }
  tick();
  countdown = setInterval(tick, 1000);
}

// The host's browser closes the rooms when their time is up.
function timeLimit() {
  clearTimeout(autoClose);
  var left = secondsLeft();
  if (left === null || roleOf(M.me) !== "host") return;
  autoClose = setTimeout(function () {
    var p = plan();
    if (p && p.open) hostOp({ op: "close" });
  }, left * 1000);
}

// The time left, ticking in the panel.
setInterval(function () {
  if (M.panel !== "rooms" || secondsLeft() === null) return;
  sec.querySelectorAll(".room-status").forEach(function (line) {
    line.textContent = line.textContent.replace(/\d+:\d\d/, clock(secondsLeft()));
  });
}, 1000);

on("breakout-move", function () { moveNow(); });
on("breakout-closing", closing);
on("help-asked", function (data) {
  var room = roomById(data.room);
  banner((data.from || "Someone") + " asked for help" + (room ? " in " + room.name : "") + ".",
    room ? [{ label: "Join room", primary: true, fn: function () { goTo(room.id); } }] : [], 20000);
});
on("meta", function () {
  var p = plan();
  if (p) invite(p);
  timeLimit();
  redraw();
});
on("panel", function (name) { if (name === "rooms") draw(); });
on("joined", redraw);
on("left", redraw);
on("connected", redraw);
