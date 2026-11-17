/* Small sounds made on the spot with Web Audio: a chime for chat, a rising
 * or falling pair for someone joining or leaving, and a tone to test the
 * speaker. No files to fetch. */
var ctx = null;

function audio() {
  if (!ctx) {
    var Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return null;
    ctx = new Ctx();
  }
  if (ctx.state === "suspended") ctx.resume().catch(function () {});
  return ctx;
}

function note(freq, start, length, volume, sinkId) {
  var a = audio();
  if (!a) return;
  var osc = a.createOscillator();
  var gain = a.createGain();
  osc.type = "sine";
  osc.frequency.value = freq;
  gain.gain.setValueAtTime(0, a.currentTime + start);
  gain.gain.linearRampToValueAtTime(volume || 0.12, a.currentTime + start + 0.02);
  gain.gain.exponentialRampToValueAtTime(0.0001, a.currentTime + start + length);
  osc.connect(gain).connect(a.destination);
  osc.start(a.currentTime + start);
  osc.stop(a.currentTime + start + length + 0.05);
  if (sinkId && a.setSinkId) a.setSinkId(sinkId).catch(function () {});
}

export function chime() { note(880, 0, 0.18); note(1320, 0.09, 0.22); }
export function joinSound() { note(660, 0, 0.15); note(990, 0.12, 0.2); }
export function leaveSound() { note(990, 0, 0.15); note(660, 0.12, 0.2); }

export function testTone(sinkId) {
  [523, 659, 784, 1047].forEach(function (f, i) { note(f, i * 0.22, 0.3, 0.2, sinkId); });
}
