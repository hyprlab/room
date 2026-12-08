/* Chat sealed end to end. A message's content ({t: text, f: a file's name,
 * type, size and key}) is sealed before it is sent: to everyone or the
 * hosts with a key made from the sender's media key, privately with the key
 * the two people share. The server keeps and passes on
 * "e2ee1.<s|p>.<key index>.<nonce>.<ciphertext>" and never the content. A
 * file is sealed with a key of its own, which travels inside the message.
 * room-core's e2ee.rs reads and writes the same. */
import { M } from "./m-core.js";
import { keyOf, myIndex, pairKey } from "./m-e2ee.js";
import { b64, unb64, random, text, derive, aesKey, seal, open } from "./m-crypto.js";

var VERSION = "e2ee1";
var dec = new TextDecoder();

function keyFor(kind, from, to, n) {
  if (kind === "p") return pairKey(from === M.me ? to : from, "chat");
  var raw = keyOf(from, n);
  return raw ? derive(raw, "chat") : Promise.reject(new Error("no key yet"));
}

function joined(a, b) {
  var out = new Uint8Array(a.length + b.length);
  out.set(a);
  out.set(b, a.length);
  return out;
}

export function sealMessage(to, content) {
  var kind = to === "everyone" || to === "hosts" ? "s" : "p";
  var n = kind === "s" ? myIndex() : 0;
  return keyFor(kind, M.me, to, n)
    .then(function (key) { return seal(key, text(JSON.stringify(content)), M.me + "|" + to); })
    .then(function (sealed) { return [VERSION, kind, n, b64(sealed.slice(0, 12)), b64(sealed.slice(12))].join("."); });
}

// A message's content, or null while its key hasn't come (or never will:
// it was sent before I joined).
export function openMessage(m) {
  var parts = String(m.body || "").split(".");
  if (parts.length !== 5 || parts[0] !== VERSION) return Promise.resolve(null);
  return keyFor(parts[1], m.from, m.to, Number(parts[2]))
    .then(function (key) { return open(key, joined(unb64(parts[3]), unb64(parts[4])), m.from + "|" + m.to); })
    .then(function (bytes) { return JSON.parse(dec.decode(bytes)); })
    .catch(function () { return null; });
}

// A file sealed with a key of its own: the blob to upload, and what the
// message carries so others can open it.
export function sealFile(file) {
  var raw = random(32);
  return Promise.all([aesKey(raw), file.arrayBuffer()])
    .then(function (both) { return seal(both[0], both[1], "file"); })
    .then(function (sealed) {
      var info = { name: file.name, type: file.type || "application/octet-stream", size: file.size, k: b64(raw) };
      return { blob: new Blob([sealed]), info: info };
    });
}

export function openFile(url, info) {
  return fetch(url).then(function (r) {
    if (!r.ok) throw new Error("The file is no longer here.");
    return r.arrayBuffer();
  }).then(function (data) {
    return aesKey(unb64(info.k)).then(function (key) { return open(key, data, "file"); });
  }).then(function (bytes) { return new Blob([bytes], { type: info.type }); });
}
