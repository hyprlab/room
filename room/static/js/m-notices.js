/* What the server tells this browser: someone asks me to unmute, the host
 * muted me, changed my rights, made someone host, moved me, broadcast a
 * message. Messages other modules own (chat, polls, breakout rooms, the
 * waiting room) are passed on through the bus. */
import { M, on, emit } from "./m-core.js";
import { openDialog, closeDialog } from "./dialogs.js";
import { setMic, setCam } from "./m-media.js";
import { banner } from "./m-ui.js";
import { toast, toastError } from "./toast.js";

var asked = null;

function ask(data) {
  asked = data.what;
  document.getElementById("ask-title").textContent =
    data.what === "video" ? "The host asks you to start your video" : "The host asks you to unmute";
  document.getElementById("ask-text").textContent = (data.from || "The host") +
    (data.what === "video" ? " would like to see you." : " would like to hear you.");
  document.getElementById("ask-yes").textContent = data.what === "video" ? "Start video" : "Unmute";
  openDialog("dlg-ask");
}

document.getElementById("ask-yes").addEventListener("click", function () {
  closeDialog(document.getElementById("dlg-ask"));
  (asked === "video" ? setCam(true) : setMic(true)).catch(toastError);
});

var PASS_ON = {
  chat: "chat", chat_update: "chat", poll: "poll", poll_results: "poll", waiting: "waiting-changed",
  breakout_move: "breakout-move", breakout_closing: "breakout-closing", help: "help-asked"
};

var HANDLERS = {
  ask: ask,
  muted: function (d) {
    toast((d.from || "The host") + (d.what === "camera" ? " stopped your video." : " muted you."));
  },
  muted_all: function (d) { toast((d.from || "The host") + " muted everyone."); },
  rights: function () { emit("rights"); },
  host: function (d) {
    toast(d.identity === M.me ? "You are now the host." : (d.name || "Someone") + " is now the host.");
  },
  suspended: function () { toast("The host has paused everyone's video, audio and sharing."); },
  ended: function () { emit("gone", "ended"); },
  to_waiting: function () { emit("to-waiting"); },
  broadcast: function (d) { banner((d.from || "The host") + ": " + d.text, [], 15000); }
};

on("server", function (data) {
  if (PASS_ON[data.type]) emit(PASS_ON[data.type], data);
  else if (HANDLERS[data.type]) HANDLERS[data.type](data);
});
