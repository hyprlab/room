/* One tile per person: their camera, or their initials (or picture) when it
 * is off, their name, a muted microphone, a raised hand or other feedback,
 * the connection, and a menu. The layout decides where a tile goes and
 * whether its video is attached; this module only draws it. */
import { Track } from "livekit-client";
import { M, el, icon, initials, displayName, roleOf, on, emit, hue } from "./m-core.js";
import { pref } from "./m-prefs.js";
import { pointAt } from "./m-ui.js";

export var tiles = new Map();   // identity -> tile element
var FEEDBACK = { yes: "✅", no: "❌", slow: "⏪", fast: "⏩", away: "☕" };

function build(identity) {
  var tile = el("div", "tile");
  tile.dataset.id = identity;
  var video = el("video");
  video.playsInline = true;
  video.muted = true;
  video.autoplay = true;
  var avatar = el("div", "tile-avatar");
  avatar.appendChild(el("span"));
  var name = el("div", "tile-name");
  var mic = icon("mic-off");
  mic.classList.add("tile-mic");
  var crown = icon("crown");
  crown.classList.add("tile-role");
  name.append(mic, crown, el("span"));
  var quality = el("span", "tile-quality");
  quality.appendChild(icon("signal"));
  var menu = el("button", "tile-menu");
  menu.type = "button";
  menu.setAttribute("aria-label", "More options");
  menu.appendChild(icon("more"));
  menu.addEventListener("click", function (e) {
    e.stopPropagation();
    emit("person-menu", { identity: identity, anchor: menu });
  });
  tile.append(video, avatar, el("div", "tile-badges"), name, quality, menu);
  tile.addEventListener("dblclick", function () { emit("pin", identity); });
  tile.addEventListener("contextmenu", function (e) { emit("person-menu", { identity: identity, anchor: pointAt(e) }); });
  return tile;
}

export function tileFor(identity) {
  var tile = tiles.get(identity);
  if (!tile) {
    tile = build(identity);
    tiles.set(identity, tile);
  }
  return tile;
}

export function dropTile(identity) {
  var tile = tiles.get(identity);
  if (!tile) return;
  detach(identity);
  tile.remove();
  tiles.delete(identity);
}

function cameraOf(p) {
  var pub = p && p.getTrackPublication(Track.Source.Camera);
  return pub && pub.track && !pub.isMuted ? pub.track : null;
}

export function hasVideo(p) { return !!cameraOf(p); }

export function isMuted(p) {
  var pub = p && p.getTrackPublication(Track.Source.Microphone);
  return !pub || pub.isMuted;
}

function badges(tile, p) {
  var box = tile.querySelector(".tile-badges");
  box.textContent = "";
  var attrs = p.attributes || {};
  if (attrs.hand) {
    var hand = el("span", "tile-badge tile-badge--hand");
    hand.appendChild(icon("hand"));
    hand.title = "Hand raised";
    box.appendChild(hand);
  }
  if (FEEDBACK[attrs.feedback]) box.appendChild(el("span", "tile-badge", FEEDBACK[attrs.feedback]));
  if ((M.meta.state.spotlight || []).indexOf(p.identity) !== -1) box.appendChild(badge("spotlight", "Spotlight"));
  else if (M.pins.indexOf(p.identity) !== -1) box.appendChild(badge("pin", "Pinned"));
}

function badge(name, title) {
  var b = el("span", "tile-badge");
  b.appendChild(icon(name));
  b.title = title;
  return b;
}

function face(tile, p) {
  var span = tile.querySelector(".tile-avatar span");
  var picture = (p.attributes || {}).avatar;
  span.textContent = picture ? "" : initials(displayName(p));
  span.style.backgroundImage = picture ? "url(" + JSON.stringify(picture) + ")" : "";
  span.style.backgroundColor = picture ? "" : hue(displayName(p));
}

// Redraw everything about a person except where their tile sits.
export function refresh(p) {
  if (!p) return;
  var tile = tileFor(p.identity);
  var mine = p.identity === M.me;
  tile.querySelector(".tile-name span").textContent = displayName(p) + (mine ? " (you)" : "");
  tile.dataset.role = roleOf(p.identity);
  tile.classList.toggle("is-muted", isMuted(p));
  tile.classList.toggle("has-video", hasVideo(p) && tile.dataset.attached === "1");
  tile.classList.toggle("is-mirrored", mine && !!pref("mirror"));
  tile.dataset.quality = p.connectionQuality || "";
  face(tile, p);
  badges(tile, p);
}

// Attach the camera to the tile's video element while the tile is showing.
export function attach(p) {
  var tile = tileFor(p.identity);
  var track = cameraOf(p);
  var video = tile.querySelector("video");
  if (!track) detach(p.identity);
  else if (tile.dataset.track !== track.sid) {
    detach(p.identity);
    track.attach(video);
    tile.dataset.track = track.sid;
  }
  tile.dataset.attached = track ? "1" : "";
  refresh(p);
}

export function detach(identity) {
  var tile = tiles.get(identity);
  if (!tile || !tile.dataset.track) return;
  var video = tile.querySelector("video");
  var p = M.room && (identity === M.me ? M.room.localParticipant : M.room.remoteParticipants.get(identity));
  var pub = p && p.getTrackPublication(Track.Source.Camera);
  if (pub && pub.track) pub.track.detach(video);
  video.srcObject = null;
  tile.dataset.track = "";
  tile.dataset.attached = "";
  tile.classList.remove("has-video");
}

export function speaking(identities) {
  tiles.forEach(function (tile, id) { tile.classList.toggle("is-speaking", identities.indexOf(id) !== -1); });
}

on("gone", function () { tiles.forEach(function (_, id) { dropTile(id); }); });
