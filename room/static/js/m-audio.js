/* Everyone's sound: each microphone and shared-screen audio gets an <audio>
 * element of its own, outside the tiles, so people off the current gallery
 * page are still heard. If the browser blocks sound until a click, a button
 * says so. */
import { Track } from "livekit-client";
import { M, on } from "./m-core.js";

var sink = document.getElementById("audio-sink");
var unlock = document.getElementById("audio-unlock");
var playing = new Map();   // track sid -> element

// Subscribe and unsubscribe events carry the track first; mute events carry
// a publication, which has no attach().
function isAudio(track) { return track && typeof track.attach === "function" && track.kind === Track.Kind.Audio; }

on("track", function (e) {
  var track = e.args[0];
  var pub = e.args[1];
  if (!isAudio(track) || !e.participant || e.participant.identity === M.me) return;
  var subscribed = pub && pub.isSubscribed && pub.track === track;
  if (subscribed && !playing.has(track.sid)) {
    var element = track.attach();
    sink.appendChild(element);
    playing.set(track.sid, element);
  } else if (!subscribed && playing.has(track.sid)) {
    track.detach(playing.get(track.sid)).forEach(function (node) { node.remove(); });
    playing.get(track.sid).remove();
    playing.delete(track.sid);
  }
});

on("audio-blocked", function (blocked) { unlock.hidden = !blocked; });
unlock.addEventListener("click", function () {
  if (M.room) M.room.startAudio().then(function () { unlock.hidden = true; });
});

on("gone", function () {
  playing.forEach(function (element) { element.remove(); });
  playing.clear();
  unlock.hidden = true;
});
