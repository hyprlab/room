/* My camera, microphone and screen. Before joining, the preview tracks are
 * made here; joining publishes those same tracks, so the browser asks for
 * permission once and the camera doesn't blink. After that, LiveKit's own
 * enable/disable calls keep the publications in step. */
import {
  Track, VideoPresets, ScreenSharePresets, createLocalAudioTrack, createLocalVideoTrack, createAudioAnalyser
} from "livekit-client";
import { M, emit, state, isHost } from "./m-core.js";
import { local, pref } from "./m-prefs.js";

export var media = { mic: null, cam: null, micOn: true, camOn: true, problem: "" };

var SOURCES = { mic: Track.Source.Microphone, cam: Track.Source.Camera, screen: Track.Source.ScreenShare };

export function canCapture() { return !!(navigator.mediaDevices && navigator.mediaDevices.getUserMedia); }
export function canShare() { return !!(navigator.mediaDevices && navigator.mediaDevices.getDisplayMedia); }

export function audioOptions() {
  return {
    deviceId: local("mic") || undefined,
    noiseSuppression: !!pref("noise_suppression"),
    echoCancellation: !!pref("echo_cancellation"),
    autoGainControl: !!pref("auto_gain")
  };
}

export function videoOptions() {
  var preset = pref("hd") ? VideoPresets.h720 : VideoPresets.h360;
  return { deviceId: local("cam") || undefined, resolution: preset.resolution, facingMode: "user" };
}

// The layers each camera sends; the server forwards the one a viewer's tile
// needs, which is what keeps fifty cameras inside everyone's bandwidth.
export function publishOptions() {
  return {
    simulcast: true,
    videoSimulcastLayers: pref("hd") ? [VideoPresets.h180, VideoPresets.h360] : [VideoPresets.h180],
    screenShareEncoding: ScreenSharePresets.h1080fps15.encoding,
    dtx: true,
    red: true
  };
}

function describe(err) {
  var name = err && err.name;
  if (name === "NotAllowedError") return "Your browser is blocking the camera or microphone. Allow them in the address bar, then reload.";
  if (name === "NotFoundError" || name === "OverconstrainedError") return "No camera or microphone was found.";
  if (name === "NotReadableError") return "Another app is using the camera or microphone.";
  return "The camera or microphone could not start.";
}

// A track, trying the remembered device first and then any device.
function make(factory, options) {
  return factory(options).catch(function (err) {
    if (!options.deviceId) throw err;
    return factory(Object.assign({}, options, { deviceId: undefined }));
  });
}

export function startPreview() {
  if (!canCapture()) {
    media.problem = window.isSecureContext ? "This browser can't use a camera or microphone."
      : "Open this meeting over HTTPS to use your camera and microphone. You can still watch and listen.";
    media.micOn = media.camOn = false;
    return Promise.resolve();
  }
  media.micOn = !(pref("mute_on_join") || M.cfg.muteOnEntry && !M.cfg.owner);
  media.camOn = !pref("video_off_on_join") && (M.cfg.owner ? M.cfg.hostVideo : M.cfg.participantVideo);
  var mic = make(createLocalAudioTrack, audioOptions()).then(function (t) { media.mic = t; });
  var cam = media.camOn ? make(createLocalVideoTrack, videoOptions()).then(function (t) { media.cam = t; }) : null;
  return Promise.allSettled([mic, cam]).then(function (results) {
    var failed = results.filter(function (r) { return r && r.status === "rejected"; });
    if (failed.length) media.problem = describe(failed[0].reason);
    if (!media.mic) media.micOn = false;
    if (!media.cam) media.camOn = false;
    emit("media");
  });
}

export function previewCamera(on) {
  media.camOn = on;
  if (!on) {
    if (media.cam) media.cam.stop();
    media.cam = null;
    emit("media");
    return Promise.resolve();
  }
  return make(createLocalVideoTrack, videoOptions()).then(function (t) {
    media.cam = t;
    media.problem = "";
    emit("media");
  }, function (err) { media.camOn = false; media.problem = describe(err); emit("media"); });
}

export function previewMic(on) {
  media.micOn = on && !!media.mic;
  emit("media");
}

// ———— in the meeting ————

export function publication(kind) {
  return M.room ? M.room.localParticipant.getTrackPublication(SOURCES[kind]) : null;
}

export function isOn(kind) {
  if (!M.room) return kind === "mic" ? media.micOn : kind === "cam" ? media.camOn : false;
  var pub = publication(kind);
  return !!(pub && pub.track && !pub.isMuted);
}

export function publishPreview() {
  var lp = M.room.localParticipant;
  var jobs = [];
  // The host may have turned on "mute on entry" since this page loaded.
  if (state("mute_on_entry") && !isHost()) media.micOn = false;
  if (media.mic) {
    jobs.push(lp.publishTrack(media.mic, Object.assign({ source: Track.Source.Microphone }, publishOptions()))
      .then(function () { if (!media.micOn) return media.mic.mute(); }));
  }
  if (media.cam && media.camOn) {
    jobs.push(lp.publishTrack(media.cam, Object.assign({ source: Track.Source.Camera }, publishOptions())));
  }
  return Promise.allSettled(jobs).then(function () { emit("media"); });
}

export function setMic(on) {
  if (!M.room) return Promise.resolve(previewMic(on));
  return M.room.localParticipant.setMicrophoneEnabled(on, audioOptions(), publishOptions())
    .then(function () { media.micOn = on; emit("media"); });
}

export function setCam(on) {
  if (!M.room) return previewCamera(on);
  return M.room.localParticipant.setCameraEnabled(on, videoOptions(), publishOptions())
    .then(function () { media.camOn = on; emit("media"); });
}

// A screen's sound as it is, not cleaned up as a voice is, and without this
// tab's own sound (the meeting), which would send everyone's voices back.
var SCREEN_SOUND = { restrictOwnAudio: true, suppressLocalAudioPlayback: false,
                     echoCancellation: false, noiseSuppression: false, autoGainControl: false };

// A screen is sharp at 15 frames a second; in a theater it is something to
// watch, so it goes at up to 60, smooth before sharp.
export function setScreen(on, withAudio) {
  var smooth = !!state("theater");
  var options = { audio: withAudio ? SCREEN_SOUND : false, selfBrowserSurface: "exclude", surfaceSwitching: "include", systemAudio: "include",
                  resolution: { width: 1920, height: 1080, frameRate: smooth ? 60 : 15 }, contentHint: smooth ? "motion" : "detail" };
  var publish = publishOptions();
  if (smooth) {
    publish.screenShareEncoding = { maxBitrate: 8e6, maxFramerate: 60, priority: "high" };
    publish.degradationPreference = "maintain-framerate";
  }
  return M.room.localParticipant.setScreenShareEnabled(on, options, publish)
    .then(function () { emit("media"); });
}

// Shared with its sound asked for, but the browser gave none: what this
// browser can share. Chrome and Edge share the computer's sound on Windows
// and ChromeOS, and a tab's sound anywhere; Firefox and Safari share none.
export function screenSoundMissing() {
  if (!M.room || M.room.localParticipant.getTrackPublication(Track.Source.ScreenShareAudio)) return "";
  var ua = navigator.userAgent;
  if (!/Chrome\//.test(ua)) {
    return "Your screen is shared without its sound: this browser can't share sound. Chrome or Edge can, " +
      "or the Room app.";
  }
  if (/Windows|CrOS/.test(ua)) {
    return "Your screen is shared without its sound. To share it, share again and turn on Share system audio " +
      "in the picker, or share a tab with Share tab audio on.";
  }
  return "Your screen is shared without its sound: here the browser shares only a tab's sound. Share a tab " +
    "with Share tab audio on, or use the Room app to share the computer's sound.";
}

export function switchDevice(kind, deviceId) {
  local(kind === "audioinput" ? "mic" : kind === "videoinput" ? "cam" : "speaker", deviceId);
  if (M.room) return M.room.switchActiveDevice(kind, deviceId);
  var track = kind === "audioinput" ? media.mic : kind === "videoinput" ? media.cam : null;
  return track ? track.restartTrack({ deviceId: deviceId }) : Promise.resolve();
}

// A meter: calls draw(level 0..1) every frame until stop() is called.
export function meter(track, draw) {
  if (!track) return function () {};
  var analyser = createAudioAnalyser(track, { cloneTrack: true });
  var frame = 0;
  (function loop() {
    draw(analyser.calculateVolume());
    frame = requestAnimationFrame(loop);
  })();
  return function () { cancelAnimationFrame(frame); analyser.cleanup(); };
}

export function stopAll() {
  [media.mic, media.cam].forEach(function (t) { if (t) t.stop(); });
  media.mic = media.cam = null;
}
