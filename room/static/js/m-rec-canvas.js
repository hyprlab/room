/* The recording's picture: a 1280x720 canvas drawn from what is on this
 * screen. A shared screen fills most of it with faces beside; in speaker view
 * the speaker fills it with faces below; otherwise the gallery, up to nine.
 * A face is the person's video, or their initials, with their name.
 *
 * It is redrawn on a timer, not on animation frames, so it keeps going when
 * the tab is in the background; browsers slow background timers to about
 * once a second, so keep the meeting tab in front while recording. */
import { Track } from "livekit-client";
import { M } from "./m-core.js";
import { sharedVideo } from "./m-share.js";

export var WIDTH = 1280, HEIGHT = 720;
var canvas = document.createElement("canvas");
canvas.width = WIDTH;
canvas.height = HEIGHT;
var g = canvas.getContext("2d");
var timer = 0;
var myScreen = null;   // a video element for my own shared screen

function tilesIn(id, max) {
  return Array.prototype.slice.call(document.querySelectorAll("#" + id + " .tile"), 0, max);
}

function ready(video) { return video && video.readyState >= 2 && video.videoWidth > 0; }

// Draw a video into the box, cropped to fill it (cover) or whole (contain).
function drawVideo(video, x, y, w, h, contain) {
  var vw = video.videoWidth, vh = video.videoHeight;
  var scale = contain ? Math.min(w / vw, h / vh) : Math.max(w / vw, h / vh);
  var dw = vw * scale, dh = vh * scale;
  g.save();
  g.beginPath();
  g.rect(x, y, w, h);
  g.clip();
  g.drawImage(video, x + (w - dw) / 2, y + (h - dh) / 2, dw, dh);
  g.restore();
}

function initials(tile, x, y, w, h) {
  var text = (tile.querySelector(".tile-avatar span") || {}).textContent || "";
  var r = Math.min(w, h) * 0.18;
  g.fillStyle = "#2F3843";
  g.beginPath();
  g.arc(x + w / 2, y + h / 2, r, 0, Math.PI * 2);
  g.fill();
  g.fillStyle = "#ECECEC";
  g.font = "700 " + Math.round(r * 0.8) + "px Inter, system-ui, sans-serif";
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.fillText(text || "?", x + w / 2, y + h / 2);
}

function nameTag(tile, x, y, h) {
  var name = ((tile.querySelector(".tile-name span") || {}).textContent || "").replace(/ \(you\)$/, "");
  if (!name) return;
  var size = Math.max(11, Math.min(18, Math.round(h / 14)));
  g.font = "600 " + size + "px Inter, system-ui, sans-serif";
  g.textAlign = "left";
  g.textBaseline = "middle";
  var w = g.measureText(name).width + size;
  g.fillStyle = "rgba(0,0,0,.62)";
  g.fillRect(x + 6, y + h - size * 2 - 6, w, size * 2);
  g.fillStyle = "#FFFFFF";
  g.fillText(name, x + 6 + size / 2, y + h - size - 6);
}

function face(tile, x, y, w, h) {
  g.fillStyle = "#1C232B";
  g.fillRect(x, y, w, h);
  var video = tile.querySelector("video");
  if (tile.classList.contains("has-video") && ready(video)) drawVideo(video, x, y, w, h, false);
  else initials(tile, x, y, w, h);
  if (tile.classList.contains("is-speaking")) {
    g.strokeStyle = "#F7DF1E";
    g.lineWidth = 3;
    g.strokeRect(x + 1.5, y + 1.5, w - 3, h - 3);
  }
  nameTag(tile, x, y, h);
}

function screenVideo() {
  var remote = sharedVideo();
  if (remote) return remote;
  var pub = M.room && M.room.localParticipant.getTrackPublication(Track.Source.ScreenShare);
  if (!pub || !pub.track) { myScreen = null; return null; }
  if (!myScreen || myScreen.dataset.track !== pub.track.mediaStreamTrack.id) {
    myScreen = document.createElement("video");
    myScreen.dataset.track = pub.track.mediaStreamTrack.id;
    myScreen.muted = true;
    myScreen.srcObject = new MediaStream([pub.track.mediaStreamTrack]);
    myScreen.play().catch(function () {});
  }
  return myScreen;
}

// The grid of 16:9 cells with the largest cells for n faces, centered.
function grid(tiles, x, y, w, h) {
  var n = tiles.length, gap = 6, best = null;
  for (var cols = 1; cols <= n; cols++) {
    var rows = Math.ceil(n / cols);
    var cw = Math.min((w - gap * (cols - 1)) / cols, ((h - gap * (rows - 1)) / rows) * 16 / 9);
    if (!best || cw > best.cw) best = { cols: cols, rows: rows, cw: cw, ch: cw * 9 / 16 };
  }
  if (!best) return;
  var left = x + (w - best.cols * best.cw - gap * (best.cols - 1)) / 2;
  var top = y + (h - best.rows * best.ch - gap * (best.rows - 1)) / 2;
  tiles.forEach(function (tile, i) {
    face(tile, left + (i % best.cols) * (best.cw + gap), top + Math.floor(i / best.cols) * (best.ch + gap), best.cw, best.ch);
  });
}

function withScreen(screen) {
  drawVideo(screen, 0, 0, 1040, HEIGHT, true);
  var faces = tilesIn("strip", 6);
  var h = Math.min(135, (HEIGHT - 6 * 7) / Math.max(faces.length, 1));
  faces.forEach(function (tile, i) { face(tile, 1046, 6 + i * (h + 6), 228, h); });
}

function speaker() {
  var main = tilesIn("grid", 1)[0];
  var strip = tilesIn("strip", 6);
  var mainH = strip.length ? HEIGHT - 150 : HEIGHT;
  if (main) face(main, 0, 0, WIDTH, mainH);
  strip.forEach(function (tile, i) { face(tile, 6 + i * 212, mainH + 6, 206, 138); });
}

function draw() {
  g.fillStyle = "#13181E";
  g.fillRect(0, 0, WIDTH, HEIGHT);
  var screen = screenVideo();
  if (screen && ready(screen)) withScreen(screen);
  else if (M.view === "speaker") speaker();
  else grid(tilesIn("grid", 9), 6, 6, WIDTH - 12, HEIGHT - 12);
}

export function startCanvas(fps) {
  draw();
  clearInterval(timer);
  timer = setInterval(draw, 1000 / fps);
  return canvas.captureStream(fps).getVideoTracks()[0];
}

export function stopCanvas() {
  clearInterval(timer);
  myScreen = null;
}
