/* The schedule dialog: a new meeting, or editing one (any [data-edit-meeting]
 * button). Times are entered in the meeting's timezone. "No set time" makes
 * the meeting always available instead ([data-create-meeting] opens the
 * dialog with it ticked); the fields that need a time ([data-timed]) hide. */
import { api, get, setBusy } from "./api.js";
import { onOpen, openDialog } from "./dialogs.js";
import { formError } from "./dom.js";
import { remember } from "./restore.js";
import { reloadWith, toastError } from "./toast.js";

var form = document.getElementById("schedule-form");
var pending = null;

function $(id) { return document.getElementById(id); }

// "2026-11-18T09:30", the wall-clock time of an instant in a timezone.
function localInput(date, zone) {
  var parts = {};
  new Intl.DateTimeFormat("en-US", {
    timeZone: zone, hourCycle: "h23", year: "numeric", month: "2-digit", day: "2-digit",
    hour: "2-digit", minute: "2-digit"
  }).formatToParts(date).forEach(function (p) { parts[p.type] = p.value; });
  return parts.year + "-" + parts.month + "-" + parts.day + "T" + parts.hour + ":" + parts.minute;
}

function browserZone(fallback) {
  var zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  var known = Array.prototype.some.call($("sf-timezone").options, function (o) { return o.value === zone; });
  return known ? zone : fallback;
}

function nextHalfHour() {
  var d = new Date(Date.now() + 30 * 60000);
  d.setMinutes(d.getMinutes() < 30 ? 30 : 60, 0, 0);
  return d;
}

function randomPasscode() {
  var chars = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789", out = "";
  var bytes = crypto.getRandomValues(new Uint8Array(8));
  bytes.forEach(function (b) { out += chars[b % chars.length]; });
  return out;
}

function setOptions(options) {
  form.querySelectorAll("[data-option]").forEach(function (el) {
    var value = options[el.getAttribute("data-option")];
    if (el.type === "checkbox") el.checked = !!value;
    else if (value !== undefined) el.value = value;
  });
}

function fill(m) {
  $("sf-id").value = m.id || "";
  $("sf-topic").value = m.topic || "";
  $("sf-agenda").value = m.agenda || "";
  $("sf-timezone").value = m.timezone;
  $("sf-start").value = localInput(m.start ? new Date(m.start) : nextHalfHour(), m.timezone);
  $("sf-duration").value = String(m.duration || 60);
  $("sf-recurrence").value = m.recurrence || "none";
  $("sf-passcode").value = m.passcode;
  $("sf-alt").value = m.altHosts || "";
  $("sf-anytime").checked = m.kind === "anytime";
  setOptions(m.options || {});
  // Instant meetings and the personal room have no time, and stay that way.
  $("sf-anytime-row").hidden = m.kind === "instant" || m.kind === "personal";
  timed();
  formError($("sf-error"), null);
}

function timed() {
  var on = !$("sf-anytime-row").hidden && !$("sf-anytime").checked;
  $("sf-start").required = on;
  form.querySelectorAll("[data-timed]").forEach(function (el) { el.hidden = !on; });
  var what = $("sf-theater").checked ? "theater" : "meeting";
  $("sf-topic").placeholder = $("sf-topic").placeholder.replace(/(Meeting|Theater)$/, what === "theater" ? "Theater" : "Meeting");
  $("schedule-title").textContent = $("sf-id").value ? "Edit " + what
    : ($("sf-anytime").checked ? "Create a " : "Schedule a ") + what;
}

function blank(theater) {
  var defaults = JSON.parse(form.getAttribute("data-defaults") || "{}");
  if (theater) Object.assign(defaults, theaterOptions());
  return { timezone: browserZone($("sf-timezone").value), passcode: randomPasscode(), options: defaults };
}

// A theater starts as an audience (options.THEATER); ticking it sets those.
function theaterOptions() { return JSON.parse(form.getAttribute("data-theater") || "{}"); }

function collect() {
  var options = {};
  form.querySelectorAll("[data-option]").forEach(function (el) {
    options[el.getAttribute("data-option")] = el.type === "checkbox" ? el.checked : el.value;
  });
  return {
    topic: $("sf-topic").value, agenda: $("sf-agenda").value, start: $("sf-start").value,
    timezone: $("sf-timezone").value, duration: parseInt($("sf-duration").value, 10),
    recurrence: $("sf-recurrence").value, anytime: $("sf-anytime").checked, passcode: $("sf-passcode").value.trim(),
    altHosts: $("sf-alt").value, options: options
  };
}

if (form) {
  onOpen("schedule-modal", function () {
    fill(pending || blank());
    pending = null;
  });

  $("sf-anytime").addEventListener("change", timed);
  $("sf-theater").addEventListener("change", function () {
    if ($("sf-theater").checked) setOptions(theaterOptions());
    timed();
  });

  document.addEventListener("click", function (e) {
    if (e.target.closest("[data-create-meeting]") || e.target.closest("[data-schedule-theater]")) {
      pending = e.target.closest("[data-schedule-theater]") ? blank(true) : Object.assign(blank(), { kind: "anytime" });
      openDialog("schedule-modal");
      return;
    }
    var btn = e.target.closest("[data-edit-meeting]");
    if (!btn) return;
    get("/meetings/" + btn.getAttribute("data-edit-meeting") + ".json").then(function (data) {
      pending = data.meeting;
      openDialog("schedule-modal");
    }).catch(toastError);
  });

  form.addEventListener("submit", function (e) {
    e.preventDefault();
    var id = $("sf-id").value, btn = form.querySelector("[type=submit]");
    setBusy(btn, true);
    var data = collect();
    api(id ? "/meetings/" + id : "/meetings", data).then(function () {
      document.getElementById("schedule-modal").close();
      var what = data.options.theater ? "Theater" : "Meeting";
      reloadWith(what + (id ? " saved" : data.anytime ? " created" : " scheduled"));
    }).catch(function (err) {
      formError($("sf-error"), err.message);
    }).finally(function () { setBusy(btn, false); });
  });

  remember("schedule-modal", {
    save: function () { return Object.assign({ id: $("sf-id").value }, collect()); },
    restore: function (d, s) {
      pending = Object.assign({}, s, { start: null, kind: s.anytime ? "anytime" : undefined });
      openDialog("schedule-modal");
      if (s.start) $("sf-start").value = s.start;
    }
  });
}
