/* Timezone pickers: each select[data-timezones] arrives holding only its
 * current choice; the full list comes from the browser, which knows the
 * same names as the server, rather than as a few hundred options per page. */
var zones = [];
try { zones = Intl.supportedValuesOf("timeZone"); } catch (_) {}
if (zones.indexOf("UTC") === -1) zones = zones.concat(["UTC"]);

document.querySelectorAll("select[data-timezones]").forEach(function (select) {
  var chosen = select.value;
  var fragment = document.createDocumentFragment();
  zones.forEach(function (zone) {
    if (zone === chosen) return;
    var option = document.createElement("option");
    option.value = zone;
    option.textContent = zone.replace(/_/g, " ");
    fragment.appendChild(option);
  });
  select.appendChild(fragment);
  // Sorted with the current one in its place.
  var options = Array.prototype.slice.call(select.options).sort(function (a, b) {
    return a.value.localeCompare(b.value);
  });
  select.replaceChildren.apply(select, options);
  select.value = chosen;
});
