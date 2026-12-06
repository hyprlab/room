/* The portal's buttons that act on a meeting: start one now, copy a link
 * or an invitation, delete with Undo; and the clock on Home. */
import { api } from "./api.js";
import { copyText } from "./clipboard.js";
import { toast, toastError } from "./toast.js";

function startMeeting(btn) {
  var kind = btn.getAttribute("data-new-meeting");
  var personal = kind === "personal";
  btn.disabled = true;
  api(personal ? "/meetings/personal" : "/meetings", personal ? {} : { instant: true, theater: kind === "theater" })
    .then(function (data) { location.href = data.meeting.url; })
    .catch(function (err) { btn.disabled = false; toastError(err); });
}

function copyInvitation(id) {
  fetch("/meetings/" + id + "/invitation", { headers: { "Accept": "text/plain" } })
    .then(function (resp) {
      if (!resp.ok) throw new Error("The invitation couldn't be loaded.");
      return resp.text();
    })
    .then(function (text) { return copyText(text, "Invitation copied"); })
    .catch(toastError);
}

function deleteMeeting(btn) {
  var id = btn.getAttribute("data-delete-meeting");
  var row = btn.closest("[data-meeting]");
  api("/meetings/" + id + "/delete").then(function () {
    var onDetail = row && row.classList.contains("panel-card");
    if (onDetail) { location.href = "/meetings"; return; }
    if (row) row.hidden = true;
    toast("Meeting deleted", "Undo", function () {
      api("/meetings/" + id + "/restore")
        .then(function () { if (row) row.hidden = false; })
        .catch(toastError);
    });
  }).catch(toastError);
}

function confirmed(btn, question, url, then) {
  if (!confirm(question)) return;
  btn.disabled = true;
  api(url).then(then).catch(function (err) { btn.disabled = false; toastError(err); });
}

var ACTIONS = {
  "data-new-meeting": startMeeting,
  "data-copy-text": function (btn) {
    copyText(btn.getAttribute("data-copy-text"), btn.getAttribute("data-copied"));
  },
  "data-copy-invite": function (btn) { copyInvitation(btn.getAttribute("data-copy-invite")); },
  "data-delete-meeting": deleteMeeting,
  "data-delete-recording": function (btn) {
    confirmed(btn, "Delete this recording? The file is removed from the server for good.",
      "/recordings/" + btn.getAttribute("data-delete-recording") + "/delete",
      function () { btn.closest("[data-recording]").remove(); toast("Recording deleted"); });
  },
  "data-end-session": function (btn) {
    confirmed(btn, "End this meeting for everyone in it?",
      "/dashboard/sessions/" + btn.getAttribute("data-end-session") + "/end",
      function () { btn.closest("[data-session]").remove(); toast("Meeting ended"); });
  }
};

document.addEventListener("click", function (e) {
  for (var attr in ACTIONS) {
    var btn = e.target.closest("[" + attr + "]");
    if (btn) { ACTIONS[attr](btn); return; }
  }
});

// Home's clock, in the account's timezone.
var clock = document.getElementById("clock");
if (clock) {
  var zone = clock.getAttribute("data-timezone") || undefined;
  var timeFmt = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit", timeZone: zone });
  var dateFmt = new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric", timeZone: zone });
  var tick = function () {
    var now = new Date();
    document.getElementById("clock-time").textContent = timeFmt.format(now);
    document.getElementById("clock-date").textContent = dateFmt.format(now);
  };
  tick();
  setInterval(tick, 15000);
}
