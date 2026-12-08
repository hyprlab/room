/* The pieces end-to-end encryption is built from, all WebCrypto: P-256 key
 * pairs and ECDH, HKDF-SHA-256, AES-256-GCM, unpadded base64url. room-core's
 * e2ee.rs does the same byte for byte, so the app and browsers read each
 * other; change both together (docs/SECURITY.md has the design). */

var enc = new TextEncoder();
var SALT = enc.encode("Room E2EE v1");
var IV = 12;

export function b64(bytes) {
  var text = "";
  new Uint8Array(bytes).forEach(function (b) { text += String.fromCharCode(b); });
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function unb64(text) {
  var plain = atob(String(text).replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(plain, function (c) { return c.charCodeAt(0); });
}

export function random(n) { return crypto.getRandomValues(new Uint8Array(n)); }

export function text(value) { return enc.encode(value); }

// An AES-256-GCM key from secret bytes, for one purpose ("wrap", "chat").
export function derive(secret, info) {
  return crypto.subtle.importKey("raw", secret, "HKDF", false, ["deriveKey"]).then(function (base) {
    return crypto.subtle.deriveKey({ name: "HKDF", hash: "SHA-256", salt: SALT, info: enc.encode(info) },
      base, { name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  });
}

export function aesKey(raw) {
  return crypto.subtle.importKey("raw", raw, "AES-GCM", false, ["encrypt", "decrypt"]);
}

// Sealed: a fresh 12-byte nonce, then the ciphertext and its tag.
export function seal(key, data, aad) {
  var iv = random(IV);
  return crypto.subtle.encrypt({ name: "AES-GCM", iv: iv, additionalData: text(aad) }, key, data).then(function (ct) {
    var out = new Uint8Array(IV + ct.byteLength);
    out.set(iv);
    out.set(new Uint8Array(ct), IV);
    return out;
  });
}

export function open(key, sealed, aad) {
  var bytes = new Uint8Array(sealed);
  return crypto.subtle.decrypt({ name: "AES-GCM", iv: bytes.slice(0, IV), additionalData: text(aad) },
    key, bytes.slice(IV)).then(function (plain) { return new Uint8Array(plain); });
}

export function newPair() {
  return crypto.subtle.generateKey({ name: "ECDH", namedCurve: "P-256" }, false, ["deriveBits"]);
}

// The public half as 65 uncompressed bytes, in base64url.
export function publicOf(pair) {
  return crypto.subtle.exportKey("raw", pair.publicKey).then(b64);
}

// The 32 bytes only my pair and theirs can work out.
export function shared(pair, theirs) {
  return crypto.subtle.importKey("raw", unb64(theirs), { name: "ECDH", namedCurve: "P-256" }, false, [])
    .then(function (pub) { return crypto.subtle.deriveBits({ name: "ECDH", public: pub }, pair.privateKey, 256); })
    .then(function (bits) { return new Uint8Array(bits); });
}

// The code everyone compares: four groups of five digits from SHA-256 of
// each person's identity and public key, a line each, sorted.
export function securityCode(people) {
  var lines = people.map(function (p) { return p.identity + " " + p.pub; }).sort().join("\n");
  return crypto.subtle.digest("SHA-256", enc.encode(lines)).then(function (hash) {
    var view = new DataView(hash);
    return [0, 4, 8, 12].map(function (at) { return String(view.getUint32(at) % 100000).padStart(5, "0"); }).join(" ");
  });
}
