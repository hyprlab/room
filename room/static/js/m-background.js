/* Backgrounds: none, blur, a picture, or one of my own, chosen in the
 * settings dialog and applied to my camera whenever it runs, before joining
 * as well as in the meeting. "Adjust for low light" rides on the same
 * processor (m-bg-processor.js). */
import { on, el, phone } from "./m-core.js";
import { media, publication } from "./m-media.js";
import { pref, setPref } from "./m-prefs.js";
import { makeProcessor, loadSegmenter } from "./m-bg-processor.js";
import { toast } from "./toast.js";

var IMAGES = ["studio", "office", "dusk", "forest", "ocean", "night"];
var CUSTOM = "room-bg-custom";
var box = document.getElementById("bg-choices");
var images = {};
var queued = false;
var weak = (navigator.hardwareConcurrency || 2) < 4;

function customImage() {
  try { return localStorage.getItem(CUSTOM) || ""; } catch (_) { return ""; }
}

function picture(src) {
  if (!images[src]) {
    images[src] = new Image();
    images[src].src = src;
  }
  return images[src];
}

// What a choice means for the processor.
function effect(choice) {
  var o = { mode: "none", lowLight: !!pref("low_light"), fps: phone() ? 15 : 24 };
  if (choice === "blur-light") return Object.assign(o, { mode: "blur", blur: 6 });
  if (choice === "blur-strong") return Object.assign(o, { mode: "blur", blur: 16 });
  if (choice === "custom" && customImage()) return Object.assign(o, { mode: "image", image: picture(customImage()) });
  if (/^img:/.test(choice)) return Object.assign(o, { mode: "image", image: picture("/static/img/backgrounds/" + choice.slice(4) + ".svg") });
  return o;
}

function cameraTrack() {
  var pub = publication("cam");
  if (pub && pub.track) return pub.track;
  return media.cam || null;
}

function failed(track) {
  toast("The background couldn't start on this device, so none is used.", null, null, true);
  if (track.getProcessor()) track.stopProcessor().catch(function () {});
}

function live(track) {
  return !!(track && track.mediaStreamTrack && track.mediaStreamTrack.readyState === "live");
}

function apply() {
  queued = false;
  var track = cameraTrack();
  if (!live(track)) return;
  var wanted = effect(pref("background") || "none");
  var current = track.getProcessor();
  var needed = wanted.mode !== "none" || wanted.lowLight;
  if (!needed) {
    if (current) track.stopProcessor().catch(function () {});
    return;
  }
  var ours = current && current.name === "room-background";
  var done = ours ? current.update(wanted) : track.setProcessor(makeProcessor(wanted));
  done.catch(function () { failed(track); });
}

function schedule() {
  if (queued) return;
  queued = true;
  setTimeout(apply, 50);
}

// ———— the choices ————

function choice(id, label, thumb) {
  var b = el("button", "bg-choice" + ((pref("background") || "none") === id ? " is-active" : ""), thumb ? "" : label);
  b.type = "button";
  b.title = label;
  b.setAttribute("aria-label", label);
  if (thumb) b.style.backgroundImage = "url(" + JSON.stringify(thumb) + ")";
  b.addEventListener("click", function () { choose(id); });
  return b;
}

function choose(id) {
  if (id !== "none") loadSegmenter().catch(function () {});
  setPref("background", id);
  draw();
}

function upload() {
  var input = el("input");
  input.type = "file";
  input.accept = "image/*";
  input.addEventListener("change", function () {
    var file = input.files[0];
    if (!file) return;
    var img = new Image();
    img.onload = function () {
      var c = document.createElement("canvas");
      c.width = 1280;
      c.height = 720;
      var scale = Math.max(1280 / img.width, 720 / img.height);
      c.getContext("2d").drawImage(img, (1280 - img.width * scale) / 2, (720 - img.height * scale) / 2,
        img.width * scale, img.height * scale);
      try { localStorage.setItem(CUSTOM, c.toDataURL("image/jpeg", 0.82)); } catch (_) {
        toast("That picture is too large to keep in this browser.", null, null, true);
        return;
      }
      delete images[customImage()];
      URL.revokeObjectURL(img.src);
      choose("custom");
    };
    img.src = URL.createObjectURL(file);
  });
  input.click();
}

function draw() {
  box.textContent = "";
  box.appendChild(choice("none", "None"));
  if (weak && phone()) {
    box.appendChild(el("p", "hint", "Backgrounds need a faster device than this one."));
    return;
  }
  box.appendChild(choice("blur-light", "Blur"));
  box.appendChild(choice("blur-strong", "Strong blur"));
  IMAGES.forEach(function (name) {
    box.appendChild(choice("img:" + name, name.charAt(0).toUpperCase() + name.slice(1), "/static/img/backgrounds/" + name + ".svg"));
  });
  if (customImage()) box.appendChild(choice("custom", "My picture", customImage()));
  var add = el("button", "bg-choice bg-choice--add", "Upload a picture");
  add.type = "button";
  add.addEventListener("click", upload);
  box.appendChild(add);
}

draw();
on("media", schedule);
on("track", schedule);
on("connected", schedule);
on("prefs", function (key) { if (key === "background" || key === "low_light") schedule(); });
