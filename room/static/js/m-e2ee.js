/* End-to-end encryption, in every meeting (e2ee.py has the design). Each
 * browser makes a key pair once a page, and a media key of its own that
 * LiveKit encrypts its audio, video and data with. The media key goes to
 * each other person sealed with a key only the two of them can work out
 * (ECDH), through the server, which can't open it. When someone leaves,
 * everyone makes a new media key, so the one who left can't follow. The
 * security code lets people check aloud that no one swapped keys. */
import { BaseKeyProvider, isE2EESupported } from "livekit-client";
import { M, on, emit, post, everyone } from "./m-core.js";
import { b64, unb64, random, derive, seal, open, newPair, publicOf, shared, securityCode } from "./m-crypto.js";

var RING = 16;
// How long others get to hear of a new key before I send with it.
var SWITCH_MS = 1000;

class Keys extends BaseKeyProvider {
  constructor() { super({ sharedKey: false, ratchetWindowSize: 0, failureTolerance: -1, keyringSize: RING }); }

  // LiveKit derives each frame key from the raw key with PBKDF2, as the
  // app's WebRTC does.
  put(identity, index, raw) {
    var self = this;
    return crypto.subtle.importKey("raw", raw, { name: "PBKDF2" }, false, ["deriveBits", "deriveKey"])
      .then(function (material) { self.onSetEncryptionKey(material, identity, index); });
  }
}

var keys = new Keys();
var pair = null;
var myPub = "";
var mine = { n: 0, raw: null, old: {} };   // my media key, and my earlier ones by index
var theirs = {};                           // identity -> { pub, raw: {index: bytes} }
var handed = {};                           // identity -> "pub:index" I last sealed for
var queue = [];
var flushing = null;

export function supported() {
  return !!(window.isSecureContext && window.crypto && crypto.subtle && isE2EESupported());
}

// What a Room needs to encrypt: the key provider and LiveKit's worker.
export function encryption() {
  return { keyProvider: keys, worker: new Worker(M.cfg.e2eeWorker, { type: "module" }) };
}

export function prepare() {
  if (pair) return Promise.resolve();
  mine.raw = random(32);
  return newPair().then(function (made) { pair = made; return publicOf(made); }).then(function (pub) { myPub = pub; });
}

// Once in a room: my key for my own media, my public key shown to everyone,
// and my key sealed for whoever is here.
export function start() {
  return keys.put(M.me, mine.n, mine.raw).then(function () {
    handed = {};
    return post("e2ee", { pub: myPub });
  }).then(function () { everyone().forEach(offer); emit("e2ee"); });
}

export function pubOf(identity) {
  if (identity === M.me) return myPub;
  var p = M.room && M.room.remoteParticipants.get(identity);
  return (p && p.attributes && p.attributes.e2ee) || (theirs[identity] && theirs[identity].pub) || "";
}

// Someone's media key at an index, mine included: what sealed their chat.
export function keyOf(identity, index) {
  if (identity === M.me) return index === mine.n ? mine.raw : mine.old[index];
  return theirs[identity] && theirs[identity].raw[index];
}

export function myIndex() { return mine.n; }

// The key two people share, for one purpose ("wrap", "chat").
export function pairKey(identity, info) {
  var pub = pubOf(identity);
  if (!pub || !pair) return Promise.reject(new Error("no key yet"));
  return shared(pair, pub).then(function (secret) { return derive(secret, info); });
}

function offer(p) {
  var pub = p.attributes && p.attributes.e2ee;
  if (p.identity === M.me || !pub || handed[p.identity] === pub + ":" + mine.n) return;
  handed[p.identity] = pub + ":" + mine.n;
  queue.push(p.identity);
  if (!flushing) flushing = Promise.resolve().then(flush);
}

function flush() {
  var who = queue.splice(0);
  var n = mine.n;
  var raw = mine.raw;
  return Promise.all(who.map(function (to) {
    return pairKey(to, "wrap").then(function (key) { return seal(key, raw, M.me + "|" + to + "|" + n); })
      .then(function (sealed) { return { to: to, key: b64(sealed) }; }, function () { return null; });
  })).then(function (items) {
    items = items.filter(Boolean);
    if (items.length) return post("e2ee/keys", { n: n, pub: myPub, keys: items });
  }).catch(function (err) { console.error("[room] e2ee keys", err); })
    .finally(function () { flushing = queue.length ? Promise.resolve().then(flush) : null; });
}

// A sealed key from someone: open it and give it to LiveKit.
function received(msg) {
  var p = M.room && M.room.remoteParticipants.get(msg.from);
  var shown = p && p.attributes && p.attributes.e2ee;
  if (shown && shown !== msg.pub) return;
  theirs[msg.from] = theirs[msg.from] || { pub: msg.pub, raw: {} };
  theirs[msg.from].pub = msg.pub;
  shared(pair, msg.pub).then(function (secret) { return derive(secret, "wrap"); })
    .then(function (key) { return open(key, unb64(msg.key), msg.from + "|" + M.me + "|" + msg.n); })
    .then(function (raw) {
      theirs[msg.from].raw[msg.n] = raw;
      return keys.put(msg.from, msg.n, raw);
    })
    .then(function () { emit("e2ee-key", msg.from); emit("e2ee"); })
    .catch(function () { console.warn("[room] a key from " + msg.from + " didn't open"); });
}

// Someone left: a new key of my own, handed to everyone still here, then
// used once they have had a moment to take it.
function rotate(left) {
  if (left) delete theirs[left.identity];
  mine.old[mine.n] = mine.raw;
  mine.n = (mine.n + 1) % RING;
  mine.raw = random(32);
  var n = mine.n;
  var raw = mine.raw;
  handed = {};
  everyone().forEach(offer);
  setTimeout(function () { if (mine.n === n) keys.put(M.me, n, raw); }, SWITCH_MS);
  emit("e2ee");
}

// The code for everyone here, or "" while someone's key is missing.
export function code() {
  var people = everyone().map(function (p) { return { identity: p.identity, pub: pubOf(p.identity) }; });
  if (!myPub || people.some(function (p) { return !p.pub; })) return Promise.resolve("");
  return securityCode(people);
}

on("joined", function (e) { if (e.participant) offer(e.participant); });
on("person", function (e) { if (e.participant) { offer(e.participant); emit("e2ee"); } });
on("left", function (e) { if (M.room && e.participant) rotate(e.participant); });
on("server", function (data) { if (data.type === "e2ee-key" && pair) received(data); });
