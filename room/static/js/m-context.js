/* The stage's right-click menu: in a theater, what to do with the screen;
 * in a meeting, the view; then full screen, what shows, and the invite
 * link. A tile has its person's menu instead (m-tiles.js), and the
 * whiteboard's and annotation's drawing surfaces keep the browser's. */
import { M, emit } from "./m-core.js";
import { menuAt, pointAt, item, sep } from "./m-ui.js";
import { pref, togglePref } from "./m-prefs.js";
import { setView } from "./m-layout.js";
import { isOn, canShare } from "./m-media.js";
import { toggleShare, allowed } from "./m-toolbar.js";
import { currentFilm, stopFilm, pickFilm, canStream } from "./m-film.js";
import { theater } from "./m-theater.js";
import { watching, qualityMenu } from "./m-watch.js";
import { copyInvite } from "./m-settings.js";

function stopSharing() {
  if (currentFilm()) stopFilm();
  else toggleShare(false);
}

// Something to show, for whoever may share.
function offerItems(pop) {
  if (!allowed("screen_share")) return;
  if (canStream()) pop.appendChild(item("Play a video file", pickFilm, { icon: "film" }));
  if (canShare()) pop.appendChild(item("Share screen", function () { toggleShare(false); }, { icon: "share" }));
}

// A theater's screen: stop for the one sharing, the picture's quality for
// those watching, something to show otherwise.
function screenItems(pop, at) {
  var before = pop.children.length;
  if (isOn("screen") || currentFilm()) pop.appendChild(item("Stop sharing", stopSharing, { icon: "share" }));
  else if (watching()) pop.appendChild(item("Picture quality", function () { qualityMenu(at); }));
  else offerItems(pop);
  if (pop.children.length > before) pop.appendChild(sep());
}

function viewItems(pop) {
  [["speaker", "Speaker view"], ["gallery", "Gallery view"]].forEach(function (v) {
    pop.appendChild(item(v[1], function () { setView(v[0]); }, { icon: v[0], on: M.view === v[0] }));
  });
  pop.appendChild(sep());
}

function choice(pop, label, key) {
  pop.appendChild(item(label, function () { togglePref(key); }, { on: !!pref(key) }));
}

function stageMenu(pop, at) {
  if (theater()) screenItems(pop, at);
  else viewItems(pop);
  if (document.fullscreenEnabled) {
    var full = !!document.fullscreenElement;
    pop.appendChild(item(full ? "Exit full screen" : "Full screen", function () { emit("fullscreen"); },
      { icon: full ? "fullscreen-exit" : "fullscreen" }));
  }
  choice(pop, "Hide self view", "hide_self");
  choice(pop, "Hide non-video participants", "hide_non_video");
  pop.appendChild(sep());
  pop.appendChild(item("Copy invite link", copyInvite, { icon: "link" }));
}

document.getElementById("stage").addEventListener("contextmenu", function (e) {
  if (!M.room || e.target.closest("canvas")) return;
  var at = pointAt(e);
  menuAt(at, function (pop) { stageMenu(pop, at); });
});
