/* A person's initials and avatar color, the same everywhere, in the
 * meeting and the portal, the web app and the desktop app (ui.rs initials
 * and hue; templating.py for the server's pages). */

// The first letters of the first and last words: "Ada Lovelace" is AL.
export function initials(name) {
  var parts = String(name || "?").trim().split(/\s+/);
  var first = Array.from(parts[0] || "?")[0] || "?";
  var last = parts.length > 1 ? Array.from(parts[parts.length - 1])[0] : "";
  return (first + last).toUpperCase();
}

// A color of the avatar palette, the same for the same name.
var HUES = [262, 200, 160, 24, 330, 290, 120, 45, 185, 0];
export function hue(seed) {
  var sum = new TextEncoder().encode(String(seed)).reduce(function (a, b) { return (Math.imul(a, 31) + b) >>> 0; }, 0);
  return "hsl(" + HUES[sum % HUES.length] + " 45% 48%)";
}
