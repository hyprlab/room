/* Choosing devices: the microphone, speaker and camera menus beside their
 * toolbar buttons, the sharing menu, and switching the camera on a phone. */
import { M, on, emit, el, isHost, state, act } from "./m-core.js";
import { togglePop, item, head, sep } from "./m-ui.js";
import { switchDevice, isOn } from "./m-media.js";
import { local, pref, togglePref } from "./m-prefs.js";
import { toggleShare, allowed } from "./m-toolbar.js";
import { pickFilm, canStream } from "./m-film.js";
import { openDialog } from "./dialogs.js";
import { toastError } from "./toast.js";

export function devices(kind) {
  if (!navigator.mediaDevices || !navigator.mediaDevices.enumerateDevices) return Promise.resolve([]);
  return navigator.mediaDevices.enumerateDevices().then(function (all) {
    return all.filter(function (d) { return d.kind === kind && d.deviceId; });
  });
}

function current(kind) {
  if (M.room) return M.room.getActiveDevice(kind) || local(kind === "audioinput" ? "mic" : kind === "videoinput" ? "cam" : "speaker");
  return local(kind === "audioinput" ? "mic" : kind === "videoinput" ? "cam" : "speaker");
}

function deviceList(pop, kind, title) {
  pop.appendChild(head(title));
  var box = el("div");
  pop.appendChild(box);
  return devices(kind).then(function (list) {
    var chosen = current(kind);
    if (!list.length) box.appendChild(el("p", "pop-head", "None found"));
    list.forEach(function (d, i) {
      var label = d.label || title.replace(/s$/, "") + " " + (i + 1);
      box.appendChild(item(label, function () { switchDevice(kind, d.deviceId).catch(toastError); },
        { on: chosen ? chosen === d.deviceId : d.deviceId === "default" }));
    });
  });
}

function settingsAt(tab) {
  return function () {
    var radio = document.querySelector('input[name="mset-tab"][value="' + tab + '"]');
    if (radio) { radio.checked = true; radio.dispatchEvent(new Event("change", { bubbles: true })); }
    openDialog("dlg-settings");
  };
}

function micMenu(pop) {
  deviceList(pop, "audioinput", "Microphones").then(function () {
    if (window.HTMLMediaElement.prototype.setSinkId) return deviceList(pop, "audiooutput", "Speakers");
  }).then(function () {
    pop.appendChild(sep());
    pop.appendChild(item("Audio settings", settingsAt("audio"), { icon: "settings" }));
  });
}

function camMenu(pop) {
  deviceList(pop, "videoinput", "Cameras").then(function (_) {
    pop.appendChild(sep());
    pop.appendChild(item("Mirror my video", function () { togglePref("mirror"); }, { on: !!pref("mirror") }));
    pop.appendChild(item("Choose a background", settingsAt("background"), { icon: "background" }));
    pop.appendChild(item("Video settings", settingsAt("video"), { icon: "settings" }));
  });
}

export function flipCamera() {
  return devices("videoinput").then(function (list) {
    if (list.length < 2) return;
    var at = list.findIndex(function (d) { return d.deviceId === current("videoinput"); });
    return switchDevice("videoinput", list[(at + 1) % list.length].deviceId);
  }).catch(toastError);
}

function shareSetting(values) { act("setting", { values: values }).catch(toastError); }

function shareMenu(pop) {
  if (state("theater") && !isOn("screen") && canStream() && allowed("screen_share")) {
    pop.appendChild(item("Play a video file", pickFilm, { icon: "film" }));
  }
  pop.appendChild(item(isOn("screen") ? "Stop sharing" : "Share screen", function () { toggleShare(false); }, { icon: "share" }));
  if (!isOn("screen")) pop.appendChild(item("Share screen with its sound", function () { toggleShare(true); }, { icon: "volume" }));
  pop.appendChild(item("Whiteboard", function () { emit("board-toggle"); }, { icon: "whiteboard" }));
  if (!isHost()) return;
  pop.appendChild(sep());
  pop.appendChild(head("Who can share"));
  pop.appendChild(item("Only the host", function () { shareSetting({ share: "host" }); }, { on: state("share") === "host" }));
  pop.appendChild(item("All participants", function () { shareSetting({ share: "all" }); }, { on: state("share") === "all" }));
  pop.appendChild(head("How many can share at once"));
  pop.appendChild(item("One at a time", function () { shareSetting({ multi_share: false }); }, { on: !state("multi_share") }));
  pop.appendChild(item("Several at once", function () { shareSetting({ multi_share: true }); }, { on: !!state("multi_share") }));
}

on("share-menu", function (anchor) { togglePop("pop-share", anchor, shareMenu); });

[["caret-mic", "pop-mic", micMenu], ["caret-cam", "pop-cam", camMenu], ["caret-share", "pop-share", shareMenu]]
  .forEach(function (spec) {
    var anchor = document.getElementById(spec[0]);
    anchor.addEventListener("click", function (e) { e.stopPropagation(); togglePop(spec[1], anchor, spec[2]); });
  });
