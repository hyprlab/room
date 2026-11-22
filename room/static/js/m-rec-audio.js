/* The recording's sound: every microphone and shared-screen audio in the
 * room, mine included, mixed into one track with Web Audio. Sources come and
 * go with the tracks while the recording runs. */
import { Track } from "livekit-client";
import { everyone, on } from "./m-core.js";

var ctx = null;
var dest = null;
var sources = new Map();   // MediaStreamTrack id -> source node

function audioTracks() {
  var found = [];
  everyone().forEach(function (p) {
    p.audioTrackPublications.forEach(function (pub) {
      var track = pub.track;
      if (track && track.mediaStreamTrack && track.mediaStreamTrack.readyState === "live" &&
          (pub.source === Track.Source.Microphone || pub.source === Track.Source.ScreenShareAudio)) {
        found.push(track.mediaStreamTrack);
      }
    });
  });
  return found;
}

// Add new tracks to the mix and drop ended ones.
export function syncMix() {
  if (!ctx) return;
  var live = audioTracks();
  var ids = new Set(live.map(function (t) { return t.id; }));
  sources.forEach(function (node, id) {
    if (!ids.has(id)) { node.disconnect(); sources.delete(id); }
  });
  live.forEach(function (t) {
    if (sources.has(t.id)) return;
    var node = ctx.createMediaStreamSource(new MediaStream([t]));
    node.connect(dest);
    sources.set(t.id, node);
  });
}

export function startMix() {
  var Ctx = window.AudioContext || window.webkitAudioContext;
  ctx = new Ctx();
  dest = ctx.createMediaStreamDestination();
  // A silent tone keeps the track producing samples when nobody talks.
  var hush = ctx.createGain();
  hush.gain.value = 0;
  var osc = ctx.createOscillator();
  osc.connect(hush).connect(dest);
  osc.start();
  syncMix();
  return dest.stream.getAudioTracks()[0];
}

export function stopMix() {
  sources.forEach(function (node) { node.disconnect(); });
  sources.clear();
  if (ctx) ctx.close().catch(function () {});
  ctx = dest = null;
}

["track", "joined", "left", "media"].forEach(function (name) { on(name, syncMix); });
