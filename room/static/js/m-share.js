/* The shared screen on the stage: someone else's is drawn large with their
 * name over it; mine is not (a screen showing itself recedes forever), so I
 * get a note and a Stop button instead. A film a host plays in a theater is
 * a shared screen too, named "film:<title>"; the host's own plays in its
 * player (m-film.js). The whiteboard, when open, takes the same place
 * (m-board.js). */
import { Track } from "livekit-client";
import { M, on, el, displayName } from "./m-core.js";
import { setScreen } from "./m-media.js";

var frame = document.getElementById("share-frame");
var video = el("video");
video.playsInline = true;
video.muted = true;
video.autoplay = true;
var label = el("div", "share-label");
var mine = el("div", "lobby-card share-mine");
var shown = null;

function mineNote() {
  mine.textContent = "";
  mine.appendChild(el("h2", "lobby-title", "You are sharing your screen"));
  mine.appendChild(el("p", "hint", "Everyone in the meeting can see it."));
  var stop = el("button", "btn btn--leave", "Stop sharing");
  stop.type = "button";
  stop.addEventListener("click", function () { setScreen(false); });
  mine.appendChild(stop);
}

function clear() {
  if (shown && shown.track) shown.track.detach(video);
  shown = null;
  video.remove();
  label.remove();
  mine.remove();
}

on("share-shown", function (active) {
  if (M.board) { clear(); return; }
  if (!active) { clear(); return; }
  if (shown && shown.track === active.track) return;
  clear();
  shown = active;
  if (active.p.identity === M.me) {
    if (M.film) return;
    mineNote();
    frame.appendChild(mine);
    return;
  }
  active.track.attach(video);
  var title = filmTitle(active.p);
  label.textContent = title ? "Now showing: " + title : displayName(active.p) + "'s screen";
  label.classList.toggle("share-label--film", !!title);
  frame.append(video, label);
});

// The title of the film someone is playing, or "" when theirs is a screen.
export function filmTitle(p) {
  var pub = p && p.getTrackPublication(Track.Source.ScreenShare);
  var name = (pub && pub.trackName) || "";
  return name.indexOf("film:") === 0 ? name.slice(5) || "A video" : "";
}

on("gone", clear);

export function sharedVideo() { return shown && shown.p.identity !== M.me ? video : null; }
export function shownShare() { return shown; }
export function sharer() { return shown ? shown.p : null; }
