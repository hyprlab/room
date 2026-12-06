/* Reactions in a theater: each one rains down over the screen, a burst of
 * the emoji falling and turning, with a pill at the top naming who sent it.
 * Pills take turns, so a crowd reacting at once still reads one name at a
 * time; the rain never waits. */
import { M, el, participant, displayName, initials } from "./m-core.js";

var BURST = 9, MOST = 150, QUEUE = 12, SHOW_MS = 2400, SLIDE_MS = 300, GAP_MS = 180;
var layer = el("div", "rain");
var pill = el("div", "rain-pill");
layer.setAttribute("aria-hidden", "true");
var falling = 0, queue = [], busy = false;

function rand(min, max) { return min + Math.random() * (max - min); }

function drop(emoji, height) {
  var p = el("span", "rain-drop", emoji);
  p.style.left = rand(2, 95).toFixed(2) + "%";
  p.style.fontSize = rand(20, 42).toFixed(0) + "px";
  p.style.setProperty("--fall", Math.round(height + 64) + "px");
  p.style.setProperty("--drift", Math.round(rand(-70, 70)) + "px");
  p.style.setProperty("--turn", Math.round(rand(-220, 220)) + "deg");
  p.style.animationDuration = rand(2.6, 4.4).toFixed(2) + "s";
  p.style.animationDelay = rand(0, 0.7).toFixed(2) + "s";
  falling++;
  p.addEventListener("animationend", function () { falling--; p.remove(); });
  layer.appendChild(p);
}

function burst(emoji) {
  var height = layer.clientHeight || 360;
  for (var i = 0; i < BURST && falling < MOST; i++) drop(emoji, height);
}

function face(p) {
  var picture = p && (p.attributes || {}).avatar;
  var span = el("span", "rain-face", picture ? "" : initials(displayName(p)));
  if (picture) span.style.backgroundImage = "url(" + JSON.stringify(picture) + ")";
  return span;
}

function next() {
  if (busy) return;
  var news = queue.shift();
  if (!news) return;
  busy = true;
  pill.textContent = "";
  var p = participant(news.identity);
  pill.append(face(p), el("span", "rain-name", news.identity === M.me ? "You" : displayName(p)), el("span", "rain-emoji", news.emoji));
  pill.classList.add("is-shown");
  setTimeout(function () {
    pill.classList.remove("is-shown");
    setTimeout(function () { busy = false; next(); }, SLIDE_MS + GAP_MS);
  }, SHOW_MS);
}

// Put the rain over this screen (the theater's frame).
export function rainOver(frame) {
  if (layer.parentNode !== frame) frame.append(layer, pill);
}

export function rain(identity, emoji) {
  burst(emoji);
  if (queue.length < QUEUE) queue.push({ identity: identity, emoji: emoji });
  next();
}
