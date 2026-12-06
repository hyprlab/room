/* Theater: a video file from the host's computer, streamed as it plays.
 * The file plays here, in a <video>; its picture is captured frame by frame,
 * so the stream runs at the film's own frame rate (up to 60), and its sound
 * through Web Audio, so the host can turn their own speakers down without
 * turning everyone's down. Both go out as the screen share, named
 * "film:<title>", so the right to share, the stage and the desktop app all
 * treat it as one. Nothing is uploaded: the file never leaves this computer
 * except as the picture and sound being played. */
import { Track, AudioPresets, VideoPreset } from "livekit-client";
import { M, on, emit, el } from "./m-core.js";
import { local } from "./m-prefs.js";
import { setScreen, isOn } from "./m-media.js";
import { toast, toastError } from "./toast.js";

// Bits per pixel per frame at 60 frames a second, and the ceiling.
export var QUALITIES = [["max", "Maximum", 0.12], ["high", "High", 0.08], ["standard", "Standard", 0.045]];
var CEILING = 25e6, FLOOR = 1.5e6;
var encoder = new TextEncoder();
var film = null;

var input = el("input");
input.type = "file";
input.accept = "video/*,.mkv,.mov,.m4v";
input.hidden = true;
document.body.appendChild(input);

export function canStream() {
  var v = document.createElement("video");
  return !!(v.captureStream || v.mozCaptureStream) && !!window.AudioContext;
}

export function pickFilm() { input.click(); }

input.addEventListener("change", function () {
  var file = input.files[0];
  input.value = "";
  if (file) play(file).catch(function (err) { stopFilm(); toastError(err); });
});

export function clock(seconds) {
  if (!isFinite(seconds)) return "--:--";
  var s = Math.max(0, Math.floor(seconds || 0));
  var h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60;
  return (h ? h + ":" + String(m).padStart(2, "0") : String(m)) + ":" + String(s % 60).padStart(2, "0");
}

export function quality() { return local("film-quality") || "high"; }

// The top layer's bitrate: enough for this many pixels at up to 60 frames.
export function bitrate(width, height, level) {
  var bpp = (QUALITIES.filter(function (q) { return q[0] === level; })[0] || QUALITIES[1])[2];
  return Math.round(Math.max(FLOOR, Math.min(CEILING, width * height * 60 * bpp)));
}

// Smaller copies for viewers on slower links, chosen with the quality menu.
function layers(width, height) {
  var short = Math.min(width, height), found = [];
  if (short > 400) found.push(new VideoPreset(640, 360, 900e3, 30));
  if (short > 800) found.push(new VideoPreset(1280, 720, 3e6, 60));
  return found;
}

function loaded(video) {
  return new Promise(function (resolve, reject) {
    video.addEventListener("loadedmetadata", resolve, { once: true });
    video.addEventListener("error", function () {
      reject(new Error("This browser can't play that file. MP4 (H.264) and WebM play everywhere."));
    }, { once: true });
  });
}

function capture(video) {
  var stream = video.captureStream ? video.captureStream() : video.mozCaptureStream();
  var track = stream.getVideoTracks()[0];
  if (!track) throw new Error("That file has no picture to show.");
  track.contentHint = "motion";
  // Playing again after the end gives the stream a new picture; it takes
  // the old one's place, which no longer moves.
  stream.addEventListener("addtrack", function (e) { if (e.track.kind === "video") renew(e.track); });
  return track;
}

function renew(track) {
  if (!film || !film.live || film.swapping) return;
  var pub = M.room && M.room.localParticipant.getTrackPublication(Track.Source.ScreenShare);
  if (!pub || !pub.track || pub.track.mediaStreamTrack === track) return;
  track.contentHint = "motion";
  film.picture = track;
  pub.track.replaceTrack(track, true).catch(toastError);
}

function sound(video) {
  var ctx = new AudioContext({ latencyHint: "playback" });
  var source = ctx.createMediaElementSource(video);
  var gain = ctx.createGain();
  gain.gain.value = parseFloat(local("film-monitor") || "1");
  var out = ctx.createMediaStreamDestination();
  out.channelCount = 2;
  source.connect(gain).connect(ctx.destination);
  source.connect(out);
  // On the speaker chosen for the meeting, where the browser can choose.
  if (ctx.setSinkId && local("speaker")) ctx.setSinkId(local("speaker")).catch(function () {});
  ctx.resume().catch(function () {});
  return { ctx: ctx, gain: gain, track: out.stream.getAudioTracks()[0] };
}

function publishPicture() {
  var v = film.video, w = v.videoWidth, h = v.videoHeight;
  film.rate = bitrate(w, h, quality());
  return M.room.localParticipant.publishTrack(film.picture, {
    source: Track.Source.ScreenShare, name: "film:" + film.title, simulcast: true,
    screenShareEncoding: { maxBitrate: film.rate, maxFramerate: 60, priority: "high" },
    screenShareSimulcastLayers: layers(w, h), videoCodec: "h264", degradationPreference: "maintain-framerate"
  });
}

function publishSound() {
  return M.room.localParticipant.publishTrack(film.sound.track, {
    source: Track.Source.ScreenShareAudio, name: "film:" + film.title, dtx: false, red: false,
    forceStereo: true, audioPreset: AudioPresets.musicHighQualityStereo
  });
}

function play(file) {
  stopFilm();
  if (isOn("screen")) setScreen(false).catch(function () {});
  var video = el("video", "film-video");
  video.playsInline = true;
  video.preload = "auto";
  video.src = URL.createObjectURL(file);
  film = M.film = { video: video, title: file.name.replace(/\.[^.]+$/, "").slice(0, 120), file: file };
  return loaded(video).then(function () {
    if (!video.videoWidth) throw new Error("That file has no picture to show.");
    film.sound = sound(video);
    return video.play();
  }).then(function () {
    film.picture = capture(video);
    return Promise.all([publishPicture(), publishSound()]);
  }).then(function () {
    film.live = true;
    tellAll();
    film.timer = setInterval(tellAll, 1000);
    emit("film", film);
    emit("media");
  });
}

export function stopFilm() {
  var done = film;
  if (!done) return;
  film = M.film = null;
  clearInterval(done.timer);
  var lp = M.room && M.room.localParticipant;
  [done.picture, done.sound && done.sound.track].forEach(function (t) {
    if (!t) return;
    if (lp) lp.unpublishTrack(t, true).catch(function () {});
    t.stop();
  });
  done.video.pause();
  URL.revokeObjectURL(done.video.src);
  if (done.sound) done.sound.ctx.close().catch(function () {});
  emit("film", null);
  emit("media");
}

// Where the film is, for the audience's progress bar, every second and at
// every pause, play and seek.
export function tellAll() {
  if (!film || !M.room) return;
  var v = film.video;
  var news = { title: film.title, playing: !v.paused && !v.ended, ended: v.ended, at: v.currentTime, length: isFinite(v.duration) ? v.duration : 0 };
  M.room.localParticipant.publishData(encoder.encode(JSON.stringify(news)), { reliable: false, topic: "film" });
  emit("film-time", news);
}

export function currentFilm() { return film; }

export function togglePlay() {
  if (!film) return;
  var v = film.video;
  (v.paused || v.ended ? v.play() : Promise.resolve(v.pause())).catch(toastError);
}

export function seek(seconds) {
  if (!film) return;
  var v = film.video;
  v.currentTime = Math.max(0, Math.min(v.duration || 0, seconds));
}

export function setMonitor(volume) {
  local("film-monitor", String(volume));
  if (film) film.sound.gain.gain.value = volume;
}

// A new quality sends the picture again at the new rate; the sound goes on.
export function setQuality(level) {
  local("film-quality", level);
  if (!film || !film.picture) return;
  var lp = M.room.localParticipant;
  var pub = lp.getTrackPublication(Track.Source.ScreenShare);
  var old = pub && pub.track;
  film.swapping = true;
  film.picture = capture(film.video);
  (old ? lp.unpublishTrack(old, true) : Promise.resolve())
    .then(publishPicture)
    .then(function () { toast("Streaming at " + (film.rate / 1e6).toFixed(1) + " Mbps"); emit("film", film); })
    .catch(toastError)
    .finally(function () { if (film) film.swapping = false; });
}

["play", "pause", "seeked", "ended"].forEach(function (name) {
  document.addEventListener(name, function (e) {
    if (!film || e.target !== film.video) return;
    if (name === "play" && film.picture && film.picture.readyState === "ended") renew(capture(film.video));
    tellAll();
  }, true);
});

on("gone", stopFilm);
on("moving", stopFilm);
// Someone shared over the film, or the film was stopped from the toolbar.
on("track", function () {
  if (!film || !film.live || film.swapping || !M.room) return;
  if (!M.room.localParticipant.getTrackPublication(Track.Source.ScreenShare)) stopFilm();
});
