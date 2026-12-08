/* The connection to the meeting: joining LiveKit's room with the token the
 * server issued, encrypted end to end (m-e2ee.js), turning LiveKit's events
 * into the bus's, moving between the main room and breakout rooms, and
 * leaving. */
import { Room, RoomEvent, DisconnectReason, Track } from "livekit-client";
import { M, emit, post, fetchJson } from "./m-core.js";
import { media, publishPreview, publishOptions } from "./m-media.js";
import { local } from "./m-prefs.js";
import { encryption, prepare, start } from "./m-e2ee.js";

var leaving = false;
var moving = false;

function signalUrl() {
  if (location.protocol === "https:") return "wss://" + location.host;
  return "ws://" + location.hostname + ":" + M.cfg.signalPort;
}

function parseMeta(text) {
  try { return JSON.parse(text || "{}"); } catch (_) { return {}; }
}

function newRoom() {
  return new Room({
    adaptiveStream: { pixelDensity: "screen" },
    dynacast: true,
    stopLocalTrackOnUnpublish: false,
    publishDefaults: publishOptions(),
    audioOutput: local("speaker") ? { deviceId: local("speaker") } : undefined,
    reconnectPolicy: undefined,
    // Media and data messages both: LiveKit encrypts each with my key.
    encryption: encryption()
  });
}

// LiveKit event -> bus event, with the participant (and track) passed on.
var PASS = [
  [RoomEvent.ParticipantConnected, "joined"], [RoomEvent.ParticipantDisconnected, "left"],
  [RoomEvent.TrackSubscribed, "track"], [RoomEvent.TrackUnsubscribed, "track"],
  [RoomEvent.TrackMuted, "track"], [RoomEvent.TrackUnmuted, "track"],
  [RoomEvent.LocalTrackPublished, "track"], [RoomEvent.LocalTrackUnpublished, "track"],
  [RoomEvent.TrackPublished, "track"], [RoomEvent.TrackUnpublished, "track"],
  [RoomEvent.ParticipantNameChanged, "person"], [RoomEvent.ParticipantAttributesChanged, "person"],
  [RoomEvent.ConnectionQualityChanged, "quality"], [RoomEvent.MediaDevicesChanged, "devices"]
];

function bind(room) {
  PASS.forEach(function (pair) {
    room.on(pair[0], function () {
      var args = Array.prototype.slice.call(arguments);
      var p = args.filter(function (a) { return a && a.identity !== undefined; })[0];
      emit(pair[1], { participant: p, args: args });
    });
  });
  room.on(RoomEvent.ActiveSpeakersChanged, function (speakers) { emit("speakers", speakers); });
  room.on(RoomEvent.RoomMetadataChanged, function (text) { setMeta(text); });
  room.on(RoomEvent.DataReceived, onData);
  room.on(RoomEvent.ParticipantPermissionsChanged, function () { emit("rights"); });
  room.on(RoomEvent.AudioPlaybackStatusChanged, function () { emit("audio-blocked", !room.canPlaybackAudio); });
  room.on(RoomEvent.Reconnecting, function () { emit("reconnecting", true); });
  room.on(RoomEvent.Reconnected, function () { emit("reconnecting", false); });
  room.on(RoomEvent.Disconnected, onDisconnected);
}

function setMeta(text) {
  M.meta = Object.assign({ state: {}, roles: {} }, parseMeta(text));
  emit("meta");
}

// Server messages arrive on topic "room" with no participant; everything else
// is from a browser, sent under its own topic.
function onData(payload, participant, kind, topic) {
  var data;
  try { data = JSON.parse(new TextDecoder().decode(payload)); } catch (_) { return; }
  if (topic === "room" && !participant) emit("server", data);
  else emit("data:" + topic, { data: data, from: participant });
}

function onDisconnected(reason) {
  if (moving || leaving) return;
  var why = {
    [DisconnectReason.PARTICIPANT_REMOVED]: "removed",
    [DisconnectReason.ROOM_DELETED]: "ended",
    [DisconnectReason.DUPLICATE_IDENTITY]: "elsewhere"
  }[reason] || "lost";
  emit("gone", why);
}

export function connect(info) {
  var room = newRoom();
  bind(room);
  M.roomName = info.room;
  return prepare().then(function () { return room.setE2EEEnabled(true); }).then(function () {
    return room.connect(signalUrl(), info.token, { autoSubscribe: true });
  }).then(function () {
    M.room = room;
    M.me = room.localParticipant.identity;
    setMeta(room.metadata);
    return start();
  }).then(function () {
    emit("connected");
    if (!room.canPlaybackAudio) emit("audio-blocked", true);
    post("presence", { here: true }).catch(function () {});
  });
}

export function join(info) {
  return connect(info).then(publishPreview);
}

// Keep my tracks across a move: they come off one room and go on the next.
function myTracks() {
  return Array.from(M.room.localParticipant.trackPublications.values())
    .filter(function (pub) { return pub.track && pub.source !== Track.Source.ScreenShare; })
    .map(function (pub) { return { track: pub.track, source: pub.source, muted: pub.isMuted }; });
}

function republish(tracks) {
  var lp = M.room.localParticipant;
  return Promise.allSettled(tracks.map(function (t) {
    return lp.publishTrack(t.track, Object.assign({ source: t.source }, publishOptions()))
      .then(function () { if (t.muted) return t.track.mute(); });
  }));
}

// To a breakout room, back to the main room, or into a fresh connection.
export function move() {
  if (!M.room) return Promise.resolve();
  moving = true;
  var tracks = myTracks();
  var old = M.room;
  return fetchJson("token").then(function (info) {
    return old.disconnect(false).then(function () {
      emit("moving");
      return connect(info);
    });
  }).then(function () { return republish(tracks); })
    .finally(function () { moving = false; emit("media"); });
}

// Sent back to the waiting room: off the media server, tracks kept for
// when the host lets me in again.
export function park() {
  if (!M.room) return Promise.resolve();
  moving = true;
  var room = M.room;
  M.room = null;
  var mic = room.localParticipant.getTrackPublication(Track.Source.Microphone);
  var cam = room.localParticipant.getTrackPublication(Track.Source.Camera);
  media.mic = mic && mic.track;
  media.micOn = !!(mic && mic.track && !mic.isMuted);
  media.cam = cam && cam.track;
  media.camOn = !!(cam && cam.track && !cam.isMuted);
  emit("moving");
  return room.disconnect(false).finally(function () { moving = false; });
}

export function leave(reason) {
  leaving = true;
  var room = M.room;
  M.room = null;
  try {
    var form = new FormData();
    form.append("here", "0");
    form.append("_csrf", document.querySelector('meta[name="csrf"]').content);
    navigator.sendBeacon("/api/m/" + M.cfg.code + "/presence", form);
  } catch (_) {}
  var done = room ? room.disconnect(true) : Promise.resolve();
  media.mic = media.cam = null;
  return done.then(function () { emit("gone", reason || "left"); });
}

window.addEventListener("pagehide", function () { if (M.room) leave("left"); });
