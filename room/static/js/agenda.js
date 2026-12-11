/* Home's list beside the tiles stays current, as the desktop app's does
 * (portal.rs): every 20 seconds, while the page is in view, Home is fetched
 * again and its panes (In progress, Scheduled) and the count over them are
 * swapped in, so a meeting that starts shows up to join. */
var panes = document.querySelectorAll("[data-agenda]");
var count = document.querySelector('.agenda-switch [value="live"] + span');

function refresh() {
  if (document.hidden) return;
  fetch(location.pathname, { credentials: "same-origin" })
    .then(function (resp) { return resp.ok ? resp.text() : null; })
    .then(function (html) {
      if (!html) return;
      var fresh = new DOMParser().parseFromString(html, "text/html");
      panes.forEach(function (pane) {
        var next = fresh.querySelector('[data-agenda="' + pane.getAttribute("data-agenda") + '"]');
        if (next) pane.replaceChildren.apply(pane, Array.from(next.childNodes));
      });
      var nextCount = fresh.querySelector('.agenda-switch [value="live"] + span');
      if (count && nextCount) count.textContent = nextCount.textContent;
    })
    .catch(function () {});
}

if (panes.length) setInterval(refresh, 20000);
