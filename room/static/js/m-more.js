/* The More menu: the tools that don't have a toolbar button of their own,
 * and on a phone, the buttons the toolbar has no room for. */
import { emit, isHost, state, phone } from "./m-core.js";
import { togglePop, item, sep, togglePanel } from "./m-ui.js";
import { openDialog } from "./dialogs.js";
import { flipCamera } from "./m-devices.js";
import { openReactions } from "./m-reactions.js";
import { securityMenu } from "./m-host.js";
import { copyInvite } from "./m-settings.js";

var btn = document.getElementById("btn-more");

function phoneItems(pop) {
  pop.appendChild(item("Chat", function () { togglePanel("chat"); }, { icon: "chat" }));
  pop.appendChild(item("Reactions", function () { setTimeout(function () { openReactions(btn); }, 0); }, { icon: "smile" }));
  pop.appendChild(item("Raise or lower hand", function () { emit("hand-toggle"); }, { icon: "hand" }));
  pop.appendChild(item("Switch camera", flipCamera, { icon: "camera-flip" }));
  if (isHost()) {
    pop.appendChild(item("Security", function () {
      setTimeout(function () { togglePop("pop-security", btn, securityMenu); }, 0);
    }, { icon: "shield" }));
  }
  pop.appendChild(sep());
}

function build(pop) {
  if (phone()) phoneItems(pop);
  if (state("whiteboard") !== false || isHost()) {
    pop.appendChild(item("Whiteboard", function () { emit("board-toggle"); }, { icon: "whiteboard" }));
  }
  if (state("polls") !== false) pop.appendChild(item("Polls", function () { togglePanel("polls"); }, { icon: "poll" }));
  if (isHost() && state("breakout_rooms") !== false || state("breakouts")) {
    pop.appendChild(item("Breakout rooms", function () { togglePanel("rooms"); }, { icon: "rooms" }));
  }
  if (state("captions") !== false) {
    pop.appendChild(item("Captions", function () { emit("captions-toggle"); }, { icon: "captions" }));
    pop.appendChild(item("Transcript", function () { togglePanel("transcript"); }, { icon: "text" }));
  }
  pop.appendChild(item("Record", function () { emit("record-toggle"); }, { icon: "record" }));
  pop.appendChild(item("Save chat", function () { emit("chat-save"); }, { icon: "download" }));
  pop.appendChild(sep());
  pop.appendChild(item("Meeting information", function () { openDialog("dlg-info"); }, { icon: "info" }));
  pop.appendChild(item("Copy invite link", copyInvite, { icon: "link" }));
  pop.appendChild(item("Connection statistics", function () { emit("stats-open"); }, { icon: "stats" }));
  pop.appendChild(item("Settings", function () { openDialog("dlg-settings"); }, { icon: "settings" }));
}

btn.addEventListener("click", function (e) { e.stopPropagation(); togglePop("pop-more", btn, build); });
