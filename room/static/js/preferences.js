/* Settings > Account, Meetings and Audio & video: the profile, picture,
 * timezone, host key and password; the defaults for new meetings; and the
 * meeting preferences. */
import { api } from "./api.js";
import { formError } from "./dom.js";
import { hue, initials } from "./names.js";
import { reloadWith, toast, toastError } from "./toast.js";

var CSRF = (document.querySelector('meta[name="csrf"]') || {}).content || "";

function save(body, message) {
  return api("/settings", body).then(function () { toast(message); }).catch(toastError);
}

// The sidebar's account row follows the name: the email stands in for it.
function showName(value) {
  var nameEl = document.getElementById("user-name");
  var emailEl = document.getElementById("user-email");
  var avatar = document.getElementById("user-avatar");
  var email = (emailEl && emailEl.textContent) || "";
  if (nameEl) nameEl.textContent = value || email;
  if (emailEl) emailEl.hidden = !value;
  // A picture stays; the initials and their color follow the name.
  if (avatar && !avatar.querySelector("img")) {
    avatar.textContent = initials(value || email);
    avatar.style.background = hue(value || email);
  }
}

var acctName = document.getElementById("acct-name");
if (acctName) {
  acctName.addEventListener("change", function () {
    var value = acctName.value.trim();
    save({ name: value }, "Name saved").then(function () { showName(value); });
  });
}

var acctZone = document.getElementById("acct-timezone");
if (acctZone) {
  acctZone.addEventListener("change", function () {
    api("/settings", { timezone: acctZone.value })
      .then(function () { reloadWith("Timezone saved"); })
      .catch(toastError);
  });
}

// A checkbox saves true or false, a select its value: under prefs or defaults.
function bindGroup(rootId, attr, key, message) {
  var root = document.getElementById(rootId);
  if (!root) return;
  root.querySelectorAll("[" + attr + "]").forEach(function (el) {
    el.addEventListener("change", function () {
      var value = el.type === "checkbox" ? el.checked : el.value;
      if (el.tagName === "SELECT" && /^\d+$/.test(value)) value = parseInt(value, 10);
      var body = {};
      body[key] = {};
      body[key][el.getAttribute(attr)] = value;
      save(body, message);
    });
  });
}
bindGroup("prefs-pane", "data-pref", "prefs", "Preference saved");
bindGroup("defaults-pane", "data-option", "defaults", "Default saved");

var hostKeyBtn = document.getElementById("acct-host-key-new");
if (hostKeyBtn) {
  hostKeyBtn.addEventListener("click", function () {
    api("/account/host-key").then(function (data) {
      document.getElementById("acct-host-key").textContent = data.host_key;
      var other = document.getElementById("host-key-value");
      if (other) other.textContent = data.host_key;
      toast("New host key made");
    }).catch(toastError);
  });
}

var avatarFile = document.getElementById("acct-avatar-file");
if (avatarFile) {
  avatarFile.addEventListener("change", function () {
    if (!avatarFile.files.length) return;
    var body = new FormData();
    body.append("avatar", avatarFile.files[0]);
    fetch("/account/avatar", { method: "POST", headers: { "X-CSRF": CSRF }, body: body })
      .then(function (resp) {
        return resp.json().then(function (data) {
          if (!resp.ok) throw new Error(data.error || "The picture couldn't be saved.");
          reloadWith("Picture saved");
        });
      }).catch(toastError);
  });
  document.getElementById("acct-avatar-remove").addEventListener("click", function () {
    api("/account/avatar/delete").then(function () { reloadWith("Picture removed"); }).catch(toastError);
  });
}

var passwordForm = document.getElementById("password-form");
if (passwordForm) {
  passwordForm.addEventListener("submit", function (e) {
    e.preventDefault();
    var errEl = document.getElementById("pw-error");
    errEl.hidden = true;
    api("/account/password", {
      current: document.getElementById("pw-current").value,
      new: document.getElementById("pw-new").value
    }).then(function () {
      passwordForm.reset();
      toast("Password updated");
    }).catch(function (err) { formError(errEl, err.message); });
  });
}
