/* In-meeting preferences: the account's when signed in (saved to it), the
 * browser's otherwise. options.py's PREFS lists them with their defaults,
 * which the page config carries. */
import { api } from "./api.js";
import { M, emit } from "./m-core.js";

var KEY = "room-prefs";

function stored() {
  try { return JSON.parse(localStorage.getItem(KEY) || "{}") || {}; } catch (_) { return {}; }
}

export function loadPrefs() {
  M.prefs = Object.assign({}, M.cfg.prefs, M.cfg.guestPrefs ? stored() : {});
  return M.prefs;
}

export function pref(key) { return M.prefs[key]; }

export function setPref(key, value) {
  M.prefs[key] = value;
  if (M.cfg.guestPrefs) {
    try { localStorage.setItem(KEY, JSON.stringify(Object.assign(stored(), { [key]: value }))); } catch (_) {}
  } else {
    var body = { prefs: {} };
    body.prefs[key] = value;
    api("/settings", body).catch(function () {});
  }
  emit("prefs", key);
}

// A yes-or-no preference turned over: a check item in a menu.
export function togglePref(key) { setPref(key, !pref(key)); }

// What this browser remembers whoever is signed in: the chosen devices and
// the name a guest joins with.
export function local(key, value) {
  var name = "room-" + key;
  try {
    if (value === undefined) return localStorage.getItem(name) || "";
    localStorage.setItem(name, value);
  } catch (_) {}
  return value;
}
