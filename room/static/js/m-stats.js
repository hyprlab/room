/* Connection statistics: what this browser sends (video layers, audio,
 * round trip, loss, jitter), what it receives, and each person's connection,
 * refreshed every two seconds while the dialog is open. */
import { Track } from "livekit-client";
import { M, on, el, everyone, displayName } from "./m-core.js";
import { openDialog } from "./dialogs.js";

var dialog = document.getElementById("dlg-stats");
var table = document.getElementById("stats-table");
var timer = 0;
var QUALITY = { excellent: "Excellent", good: "Good", poor: "Poor", lost: "Lost", unknown: "Unknown" };

function kbps(bits) { return bits ? Math.round(bits / 1000) + " kbps" : "0 kbps"; }
function ms(seconds) { return seconds === undefined ? "–" : Math.round(seconds * 1000) + " ms"; }

function local(source) {
  var pub = M.room && M.room.localParticipant.getTrackPublication(source);
  return pub && pub.track && !pub.isMuted ? pub : null;
}

function section(title, rows, cols) {
  var head = el("tr");
  var th = el("th", "", title);
  th.colSpan = cols || 2;
  head.appendChild(th);
  table.appendChild(head);
  rows.forEach(function (cells) {
    var tr = el("tr");
    cells.forEach(function (c) { tr.appendChild(el("td", "", c)); });
    table.appendChild(tr);
  });
}

function videoRows(pub, layers) {
  if (!pub) return [["Video", "Off"]];
  var top = layers[0] || {};
  var sizes = layers.filter(function (l) { return l.frameWidth; })
    .map(function (l) { return l.frameWidth + "×" + l.frameHeight; });
  return [
    ["Video", top.frameWidth ? top.frameWidth + "×" + top.frameHeight + ", " + Math.round(top.framesPerSecond || 0) + " fps" : "Starting"],
    ["Video bitrate", kbps(pub.track.currentBitrate)],
    ["Codec", String(pub.track.codec || pub.mimeType || "–").replace("video/", "")],
    ["Layers sent", sizes.length ? sizes.join(", ") : "–"]
  ];
}

function networkRows(sample) {
  var lost = sample.packetsLost || 0;
  var sent = sample.packetsSent || 0;
  return [
    ["Round trip", ms(sample.roundTripTime)],
    ["Packet loss", sent ? (100 * lost / (sent + lost)).toFixed(1) + "%" : "–"],
    ["Jitter", ms(sample.jitter)]
  ];
}

function sending() {
  var cam = local(Track.Source.Camera);
  var mic = local(Track.Source.Microphone);
  var screen = local(Track.Source.ScreenShare);
  var jobs = [cam ? cam.track.getSenderStats() : Promise.resolve([]),
              mic ? mic.track.getSenderStats() : Promise.resolve(null)];
  return Promise.all(jobs).then(function (r) {
    var layers = r[0] || [];
    var sample = layers[0] || r[1] || {};
    var rows = videoRows(cam, layers);
    rows.push(["Audio", mic ? kbps(mic.track.currentBitrate) : "Muted"]);
    if (screen) rows.push(["Screen", kbps(screen.track.currentBitrate)]);
    return rows.concat(networkRows(sample));
  });
}

function receiving() {
  var streams = 0, bits = 0, people = [];
  everyone().forEach(function (p) {
    if (p.identity === M.me) return;
    var video = p.getTrackPublication(Track.Source.Camera);
    var size = "–";
    if (video && video.track && video.isSubscribed && !video.isMuted) {
      streams += 1;
      bits += video.track.currentBitrate || 0;
      var dims = video.dimensions;
      if (dims) size = dims.width + "×" + dims.height;
    }
    p.audioTrackPublications.forEach(function (a) { if (a.track) bits += a.track.currentBitrate || 0; });
    people.push([displayName(p), QUALITY[p.connectionQuality] || "Unknown", size]);
  });
  return { totals: [["Video streams", String(streams)], ["Total received", kbps(bits)]], people: people };
}

function refresh() {
  if (!M.room || !dialog.open) return;
  sending().then(function (rows) {
    var inbound = receiving();
    table.textContent = "";
    section("Sending", rows);
    section("Receiving", inbound.totals);
    if (inbound.people.length) section("People: connection and camera", inbound.people, 3);
  }).catch(function () {});
}

on("stats-open", function () {
  table.textContent = "";
  section("Sending", [["", "Measuring…"]]);
  openDialog("dlg-stats");
  refresh();
  clearInterval(timer);
  timer = setInterval(refresh, 2000);
});
dialog.addEventListener("close", function () { clearInterval(timer); });
on("gone", function () { clearInterval(timer); });
