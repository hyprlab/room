/* Settings > About: Check for updates, for admins. */
import { get, setBusy } from "./api.js";

var button = document.getElementById("update-check");
if (button) {
  var status = document.getElementById("update-status");
  var how = document.getElementById("update-how");
  var name = button.getAttribute("data-app");
  button.addEventListener("click", function () {
    setBusy(button, true);
    get("/admin/updates").then(function (data) {
      status.textContent = name + (data.newer ? " " + data.newer + " is available." : " is up to date.");
      how.hidden = !data.newer;
    }).catch(function (err) {
      status.textContent = err.message;
      how.hidden = true;
    }).then(function () { setBusy(button, false); });
  });
}
