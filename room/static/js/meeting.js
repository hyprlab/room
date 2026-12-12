/* The meeting window's entry module (meeting.html). Each m-*.js module
 * sets itself up on import and talks to the others through m-core.js's
 * bus; this one starts the page at the pre-join screen. */
import "./dialogs.js";
import "./menus.js";
import { M, on } from "./m-core.js";
import { loadPrefs } from "./m-prefs.js";
import "./m-audio.js";
import "./m-layout.js";
import "./m-share.js";
import "./m-fit.js";
import "./m-theater.js";
import "./m-watch.js";
import "./m-player.js";
import "./m-toolbar.js";
import "./m-stage.js";
import "./m-context.js";
import "./m-people.js";
import "./m-host.js";
import "./m-chat.js";
import "./m-sidebar.js";
import "./m-cinema.js";
import "./m-cinema-controls.js";
import "./m-reactions.js";
import "./m-notices.js";
import "./m-devices.js";
import "./m-more.js";
import "./m-leave.js";
import "./m-settings.js";
import "./m-polls.js";
import "./m-rooms.js";
import "./m-board.js";
import "./m-annotate.js";
import "./m-captions.js";
import "./m-recorder.js";
import "./m-stats.js";
import "./m-background.js";
import { startPrejoin } from "./m-prejoin.js";

if (M.cfg) {
  loadPrefs();
  startPrejoin();
  on("connected", function () { document.title = M.meta.topic ? M.meta.topic + " · " + document.title.split(" · ").pop() : document.title; });
}
