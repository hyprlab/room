/* The meeting window's shared state and plumbing: the config the page was
 * rendered with, the room once connected, the room's metadata (in-meeting
 * settings and who is host), a small event bus between modules, and the
 * calls to the server. Every other m-*.js module imports from here. */
import { api, get } from "./api.js";

var configEl = document.getElementById("meeting-config");

export var M = {
  cfg: configEl ? JSON.parse(configEl.textContent) : null,
  room: null,          // the LiveKit Room while connected
  me: "",              // my identity
  meta: { state: {}, roles: {} },
  prefs: {},
  view: "gallery",
  pins: [],            // identities pinned on this screen only
  panel: null,         // the open side panel's name
  roomName: ""         // the LiveKit room: the main one or a breakout
};

var handlers = {};

export function on(name, fn) { (handlers[name] = handlers[name] || []).push(fn); }

export function emit(name, data) {
  (handlers[name] || []).forEach(function (fn) {
    try { fn(data); } catch (err) { console.error("[room] " + name, err); }
  });
}

export function url(path) { return "/api/m/" + M.cfg.code + "/" + path; }
export function post(path, body) { return api(url(path), body); }
export function fetchJson(path) { return get(url(path)); }

// A meeting action: {action, ...} to /do (control.py and moderation.py).
export function act(action, body) {
  return post("do", Object.assign({ action: action }, body || {}));
}

export function state(key) { return (M.meta.state || {})[key]; }

export function roleOf(identity) {
  var roles = M.meta.roles || {};
  if (roles[identity]) return roles[identity];
  var p = participant(identity);
  return (p && p.attributes && p.attributes.role) || "attendee";
}

export function isHost(identity) {
  var role = roleOf(identity === undefined ? M.me : identity);
  return role === "host" || role === "cohost";
}

export function participant(identity) {
  if (!M.room) return null;
  if (identity === M.me) return M.room.localParticipant;
  return M.room.remoteParticipants.get(identity) || null;
}

// Everyone in the room, me first.
export function everyone() {
  if (!M.room) return [];
  return [M.room.localParticipant].concat(Array.from(M.room.remoteParticipants.values()));
}

export function displayName(p) { return (p && (p.name || p.identity)) || "Someone"; }

// The first letters of the first and last names, as the desktop app's.
export function initials(name) {
  var parts = String(name || "?").trim().split(/\s+/);
  var first = Array.from(parts[0] || "?")[0] || "?";
  var last = parts.length > 1 ? Array.from(parts[parts.length - 1])[0] : "";
  return (first + last).toUpperCase();
}

// A color of the avatar palette, the same for the same name: as the
// desktop app's (ui.rs hue).
var HUES = [262, 200, 160, 24, 330, 290, 120, 45, 185, 0];
export function hue(seed) {
  var sum = new TextEncoder().encode(String(seed)).reduce(function (a, b) { return (Math.imul(a, 31) + b) >>> 0; }, 0);
  return "hsl(" + HUES[sum % HUES.length] + " 45% 48%)";
}

// el("div", "class", "text") — elements built with textContent, never HTML.
export function el(tag, cls, text) {
  var node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

// The inline SVG for an icon the page already drew somewhere, by name:
// templates draw each icon once into #icon-defs (see meeting.html).
export function icon(name) {
  var src = document.querySelector('#icon-defs [data-icon="' + name + '"] svg');
  return src ? src.cloneNode(true) : el("span");
}

export function copyText(text) {
  if (navigator.clipboard && window.isSecureContext) return navigator.clipboard.writeText(text);
  var area = el("textarea");
  area.value = text;
  document.body.appendChild(area);
  area.select();
  try { document.execCommand("copy"); } finally { area.remove(); }
  return Promise.resolve();
}

export function phone() { return window.matchMedia("(max-width: 760px)").matches; }
