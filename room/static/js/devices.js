/* Settings, Audio & video, Devices: the camera, microphone and speaker a
 * meeting starts with, remembered on this browser where the meeting looks
 * for them (m-prefs.js local), as the desktop app's Devices. A browser
 * names its devices only once a page may use them; until then they are
 * numbered. */

var KINDS = [
  ["dev-cam", "videoinput", "cam", "Camera"],
  ["dev-mic", "audioinput", "mic", "Microphone"],
  ["dev-speaker", "audiooutput", "speaker", "Speaker"]
];

function remembered(key, value) {
  try {
    if (value === undefined) return localStorage.getItem("room-" + key) || "";
    localStorage.setItem("room-" + key, value);
  } catch (_) {}
  return value;
}

function fill(devices) {
  KINDS.forEach(function (kind) {
    var select = document.getElementById(kind[0]);
    if (!select) return;
    var found = devices.filter(function (d) { return d.kind === kind[1]; });
    select.replaceChildren();
    select.disabled = !found.length;
    if (!found.length) { select.add(new Option("None found", "")); return; }
    found.forEach(function (d, i) { select.add(new Option(d.label || kind[3] + " " + (i + 1), d.deviceId)); });
    var chosen = remembered(kind[2]);
    select.value = found.some(function (d) { return d.deviceId === chosen; }) ? chosen : found[0].deviceId;
  });
}

function load() {
  var media = navigator.mediaDevices;
  if (!media || !media.enumerateDevices) { fill([]); return; }
  media.enumerateDevices().then(fill).catch(function () { fill([]); });
}

if (document.getElementById("dev-cam")) {
  KINDS.forEach(function (kind) {
    var select = document.getElementById(kind[0]);
    select.addEventListener("change", function () { remembered(kind[2], select.value); });
  });
  load();
}
