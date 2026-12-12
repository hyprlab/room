/* The sidebar's counts, as the desktop app's: what waits unseen on its
 * Chat and Participants tabs (unread messages, people in the waiting room)
 * and, together, on the toolbar's Sidebar button, which opens it where it
 * was last or puts it away; how many are in the meeting on Participants. */
import { M, on, everyone, isHost, state } from "./m-core.js";
import { toggleSidebar, sidebarOpen } from "./m-ui.js";
import { badge } from "./m-toolbar.js";

var button = document.getElementById("btn-sidebar");
var unseen = { chat: 0, people: 0 };

// Whether `tab` is in sight now: shown, and in full screen out.
function inSight(tab) { return M.panel === tab && (!(M.cinema && M.cinema.on) || M.cinema.out); }

function counts() {
  var total = 0;
  ["chat", "people"].forEach(function (tab) {
    var n = inSight(tab) ? 0 : unseen[tab];
    var b = document.getElementById("tab-" + tab + "-count");
    b.hidden = !n;
    b.textContent = n > 99 ? "99+" : String(n || "");
    total += n;
  });
  badge(button, total);
  button.classList.toggle("is-active", sidebarOpen());
}

function people() {
  var hide = state("show_count") === false && !isHost();
  document.getElementById("tab-people").textContent = hide ? "Participants" : "Participants (" + everyone().length + ")";
}

button.addEventListener("click", toggleSidebar);
on("chat-unread", function (n) { unseen.chat = n; counts(); });
on("waiting-count", function (n) { unseen.people = isHost() ? n : 0; counts(); });
["panel", "cinema"].forEach(function (name) { on(name, counts); });
["joined", "left", "connected", "meta"].forEach(function (name) { on(name, people); });
