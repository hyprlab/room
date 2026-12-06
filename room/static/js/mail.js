/* Settings > Email: the mail server that sends links for forgotten passwords. */
import { api, setBusy } from "./api.js";
import { formError } from "./dom.js";
import { reloadWith, toast } from "./toast.js";

var form = document.getElementById("mail-form");

function value(id) {
  return document.getElementById(id).value.trim();
}

if (form) {
  var errEl = document.getElementById("mail-error");
  var testBtn = document.getElementById("mail-test");

  form.addEventListener("submit", function (e) {
    e.preventDefault();
    formError(errEl, "");
    api("/admin/mail", {
      host: value("mail-host"),
      port: value("mail-port"),
      security: value("mail-security"),
      from: value("mail-from"),
      username: value("mail-username"),
      password: document.getElementById("mail-password").value
    }).then(function (data) {
      reloadWith(data.mail.on ? "Email settings saved" : "Email is off");
    }).catch(function (err) { formError(errEl, err.message); });
  });

  testBtn.addEventListener("click", function () {
    formError(errEl, "");
    setBusy(testBtn, true);
    api("/admin/mail/test").then(function (data) {
      toast("Test message sent to " + data.to);
    }).catch(function (err) {
      formError(errEl, err.message);
    }).finally(function () { setBusy(testBtn, false); });
  });
}
