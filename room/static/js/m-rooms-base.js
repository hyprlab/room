/* What the breakout room modules share: the plan as the host last set it,
 * which room I am in, the names of people who may now be in other rooms,
 * the time left, and going to a room (or back to the main one). */
import { M, on, el, post, everyone, displayName, isHost } from "./m-core.js";
import { move } from "./m-room.js";
import { toastError } from "./toast.js";

export var names = {};   // identity -> name, kept after people move to other rooms

function remember() {
  everyone().forEach(function (p) { names[p.identity] = displayName(p); });
}
["connected", "joined", "person"].forEach(function (name) { on(name, remember); });

export function plan() { return (M.meta.state || {}).breakouts || null; }

export function roomById(id) {
  var p = plan();
  return p ? (p.rooms || []).filter(function (r) { return r.id === id; })[0] || null : null;
}

// The breakout room I am connected to, or null in the main room.
export function myRoom() {
  var p = plan();
  if (!p) return null;
  return (p.rooms || []).filter(function (r) { return r.room === M.roomName; })[0] || null;
}

export function nameOf(identity) { return names[identity] || "Participant"; }

// People in the main room who could go to a room: everyone but hosts.
export function guests() {
  return everyone().filter(function (p) { return !isHost(p.identity); });
}

// Seconds until the rooms close on their own, or null without a time limit.
export function secondsLeft() {
  var p = plan();
  if (!p || !p.open || !p.minutes || !p.opened_at) return null;
  var ends = Date.parse(p.opened_at) + p.minutes * 60000;
  return Math.max(0, Math.round((ends - Date.now()) / 1000));
}

export function clock(seconds) {
  var m = Math.floor(seconds / 60);
  return m + ":" + String(seconds % 60).padStart(2, "0");
}

var going = false;

// To a room by id, or back to the main room with null.
export function goTo(roomId) {
  if (going) return Promise.resolve();
  going = true;
  return post("breakouts/go", { room: roomId }).then(move).catch(toastError)
    .finally(function () { going = false; });
}

export function moveNow() {
  if (going) return Promise.resolve();
  going = true;
  return move().catch(toastError).finally(function () { going = false; });
}

// A small button, for the room cards.
export function small(label, cls, fn) {
  var b = el("button", "btn btn--xs " + (cls || "btn--ghost"), label);
  b.type = "button";
  b.addEventListener("click", fn);
  return b;
}

// A redraw that waits while someone is typing in the panel.
export function calmly(section, draw) {
  return function () {
    var active = document.activeElement;
    if (active && section.contains(active) && /^(INPUT|TEXTAREA|SELECT)$/.test(active.tagName)) {
      active.addEventListener("blur", function again() {
        active.removeEventListener("blur", again);
        setTimeout(draw, 0);
      });
      return;
    }
    draw();
  };
}
