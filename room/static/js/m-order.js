/* Who shows where: the order of people in the gallery, who is "the
 * speaker" in speaker view, and who may be seen at all (focus mode, hidden
 * self view, hidden non-video participants). */
import { M, everyone, isHost, state } from "./m-core.js";
import { pref } from "./m-prefs.js";
import { hasVideo } from "./m-tiles.js";

var recent = [];        // recent speakers, most recent first (not me)
var lastSpeaker = "";

export function heard(speakers) {
  speakers.forEach(function (p) {
    if (p.identity === M.me) return;
    recent = [p.identity].concat(recent.filter(function (id) { return id !== p.identity; })).slice(0, 8);
    lastSpeaker = p.identity;
  });
}

function visible(p) {
  if (p.identity === M.me) return !pref("hide_self") || everyone().length < 2;   // alone, I stay
  if (pref("hide_non_video") && !hasVideo(p)) return false;
  if (state("focus_mode") && !isHost() && !isHost(p.identity)) {
    return (state("spotlight") || []).indexOf(p.identity) !== -1;
  }
  return true;
}

function rank(p, spotlight) {
  if (spotlight.indexOf(p.identity) !== -1) return spotlight.indexOf(p.identity);
  if (M.pins.indexOf(p.identity) !== -1) return 100 + M.pins.indexOf(p.identity);
  if (p.identity === M.me) return 200;
  return hasVideo(p) ? 300 : 400;
}

// Everyone shown, in gallery order, with recent speakers kept on page one.
export function ordered(pageSize) {
  var spotlight = state("spotlight") || [];
  var people = everyone().filter(visible);
  people.sort(function (a, b) {
    return rank(a, spotlight) - rank(b, spotlight) || (a.joinedAt || 0) - (b.joinedAt || 0);
  });
  var ids = people.map(function (p) { return p.identity; });
  recent.slice(0, Math.max(1, pageSize - 1)).forEach(function (id, k) {
    var at = ids.indexOf(id);
    var slot = pageSize - 1 - k;
    if (at >= pageSize && slot > 0) {
      ids.splice(at, 1);
      ids.splice(slot, 0, id);
    }
  });
  return ids;
}

// The person speaker view puts large.
export function featured() {
  var spotlight = state("spotlight") || [];
  if (spotlight.length) return spotlight[0];
  if (M.pins.length) return M.pins[0];
  var ids = everyone().map(function (p) { return p.identity; });
  if (lastSpeaker && ids.indexOf(lastSpeaker) !== -1) return lastSpeaker;
  return ids.length > 1 ? ids[1] : ids[0];
}
