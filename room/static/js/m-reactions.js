/* Reactions and feedback: an emoji that shows on my tile for ten seconds
 * and floats up the stage (in a theater, rains down the screen, m-rain.js),
 * the yes/no/slower/faster/away feedback, and the raised hand. Emoji go
 * browser to browser; feedback and hands go through the server, so a host
 * can lower them. */
import { M, on, emit, act, el, state, isHost, participant, displayName } from "./m-core.js";
import { togglePop, closePop } from "./m-ui.js";
import { tiles } from "./m-tiles.js";
import { pref } from "./m-prefs.js";
import { toast, toastError } from "./toast.js";
import { rain } from "./m-rain.js";

var EMOJI = ["👏", "👍", "❤️", "😂", "😮", "🎉"];
var THEATER_EMOJI = ["🔥", "😭", "😱", "🍿"];
var TONED = { 0: true, 1: true };   // clapping and thumbs up take a skin tone
var FEEDBACK = [["yes", "✅", "Yes"], ["no", "❌", "No"], ["slow", "⏪", "Slow down"],
                ["fast", "⏩", "Go faster"], ["away", "☕", "I'm away"]];
var layer = document.getElementById("reaction-layer");
var btn = document.getElementById("btn-react");
var encoder = new TextEncoder();

function toned(emoji, index) {
  var tone = pref("reaction_tone");
  return TONED[index] && tone ? emoji + String.fromCodePoint(parseInt(tone, 16)) : emoji;
}

function myHand() { return !!((participant(M.me) || {}).attributes || {}).hand; }

export function toggleHand() {
  return act("hand", { value: !myHand() }).catch(toastError);
}

function show(identity, emoji) {
  var tile = tiles.get(identity);
  if (tile) {
    var old = tile.querySelector(".tile-reaction");
    if (old) old.remove();
    var badge = el("span", "tile-reaction", emoji);
    tile.appendChild(badge);
    setTimeout(function () { badge.remove(); }, 10000);
  }
  if (state("theater")) { rain(identity, emoji); return; }
  var floater = el("span", "float-emoji", emoji);
  floater.style.left = (8 + Math.random() * 30) + "%";
  layer.appendChild(floater);
  setTimeout(function () { floater.remove(); }, 3300);
}

export function send(emoji) {
  if (state("reactions") === false && !isHost()) {
    toast("The host has turned reactions off.", null, null, true);
    return;
  }
  show(M.me, emoji);
  M.room.localParticipant.publishData(encoder.encode(JSON.stringify({ emoji: emoji })), { reliable: false, topic: "reaction" });
}

function button(label, title, fn, isOn) {
  var b = el("button", "react-btn" + (isOn ? " is-on" : ""), label);
  b.type = "button";
  b.title = title;
  b.setAttribute("aria-label", title);
  b.addEventListener("click", fn);
  return b;
}

function build(pop) {
  var row = el("div", "react-row");
  EMOJI.concat(state("theater") ? THEATER_EMOJI : []).forEach(function (emoji, i) {
    var e = toned(emoji, i);
    row.appendChild(button(e, "React " + e, function () { send(e); closePop(); }));
  });
  var feedback = el("div", "react-row");
  var mine = ((participant(M.me) || {}).attributes || {}).feedback;
  FEEDBACK.forEach(function (f) {
    feedback.appendChild(button(f[1], f[2], function () {
      act("feedback", { value: mine === f[0] ? "" : f[0] }).catch(toastError);
      document.getElementById("pop-react").hidden = true;
    }, mine === f[0]));
  });
  var hand = el("button", "btn btn--ghost btn--block react-hand", myHand() ? "Lower hand" : "Raise hand");
  hand.type = "button";
  hand.addEventListener("click", function () { toggleHand(); document.getElementById("pop-react").hidden = true; });
  pop.append(row, el("div", "pop-sep"), feedback, hand);
}

export function openReactions(anchor) { togglePop("pop-react", anchor || btn, build); }

btn.addEventListener("click", function (e) { e.stopPropagation(); openReactions(btn); });

on("data:reaction", function (e) {
  if (!e.from || typeof e.data.emoji !== "string" || e.data.emoji.length > 16) return;
  if (state("reactions") === false && !isHost(e.from.identity)) return;
  show(e.from.identity, e.data.emoji);
});

on("hand-toggle", toggleHand);

// Hosts hear about raised hands.
var hands = {};
on("person", function (e) {
  var p = e.participant;
  if (!p || p.identity === M.me) return;
  var up = !!(p.attributes || {}).hand;
  if (up && !hands[p.identity] && isHost()) {
    toast(displayName(p) + " raised their hand", "View", function () { emit("open-people"); });
  }
  hands[p.identity] = up;
});
