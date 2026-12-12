/* Leaving: a participant leaves (after asking, if they want to be asked);
 * a host can end the meeting for everyone, or hand it to someone first,
 * and the meeting's host sees End where others see Leave. */
import { M, on, emit, act, everyone, isHost, roleOf, displayName, el } from "./m-core.js";
import { openDialog, closeDialog } from "./dialogs.js";
import { pref } from "./m-prefs.js";
import { leave } from "./m-room.js";
import { toastError } from "./toast.js";

var $ = function (id) { return document.getElementById(id); };
var dialog = $("dlg-leave");

function candidates() {
  return everyone().filter(function (p) { return p.identity !== M.me; });
}

function fillHosts() {
  var select = $("leave-new-host");
  select.textContent = "";
  candidates().forEach(function (p) {
    var opt = el("option", "", displayName(p));
    opt.value = p.identity;
    select.appendChild(opt);
  });
  $("leave-assign").hidden = select.hidden = !candidates().length;
}

function goodbye() {
  closeDialog(dialog);
  return act("leave").catch(function () {}).then(function () { return leave("left"); });
}

export function askToLeave() {
  if (!M.room) return;
  var host = isHost();
  $("leave-host").hidden = !host;
  if (host) fillHosts();
  if (!host && !pref("confirm_leave")) { goodbye(); return; }
  openDialog("dlg-leave");
}

// The meeting's host ends it; a co-host or anyone else leaves.
function label() {
  var text = roleOf(M.me) === "host" ? "End" : "Leave";
  document.querySelectorAll("[data-leave]").forEach(function (b) { b.textContent = text; });
}

document.querySelectorAll("[data-leave]").forEach(function (b) { b.addEventListener("click", askToLeave); });
["meta", "connected"].forEach(function (name) { on(name, label); });
$("leave-confirm").addEventListener("click", goodbye);
$("leave-end").addEventListener("click", function () {
  closeDialog(dialog);
  act("end").catch(toastError).then(function () { emit("gone", "ended"); });
});
$("leave-assign").addEventListener("click", function () {
  var target = $("leave-new-host").value;
  if (!target) return;
  act("role", { target: target, role: "host" }).then(goodbye, toastError);
});
on("leave-ask", askToLeave);
