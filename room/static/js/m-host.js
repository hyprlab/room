/* The host's meeting-wide controls: the Security menu (lock, waiting room,
 * what participants may do, suspend), Mute all, and the participants
 * panel's More menu. Every change goes to the server, which tells every
 * browser through the room's metadata. */
import { act, state, on, isHost } from "./m-core.js";
import { togglePop, item, head, sep, confirmBox } from "./m-ui.js";
import { toast, toastError } from "./toast.js";

function set(values, done) {
  return act("setting", { values: values }).then(function () { if (done) toast(done); }).catch(toastError);
}

function toggle(key, label) {
  var on_ = !!state(key);
  return item(label, function () { var v = {}; v[key] = !on_; set(v); }, { on: on_ });
}

export function securityMenu(pop) {
  pop.appendChild(toggle("locked", "Lock meeting"));
  pop.appendChild(toggle("waiting_room", "Enable waiting room"));
  pop.appendChild(toggle("focus_mode", "Focus mode"));
  pop.appendChild(sep());
  pop.appendChild(head("Allow participants to"));
  pop.appendChild(item("Share screen", function () { set({ share: state("share") === "all" ? "host" : "all" }); },
    { on: state("share") === "all" }));
  pop.appendChild(item("Chat", function () { set({ chat: state("chat") === "none" ? "all" : "none" }); },
    { on: state("chat") !== "none" }));
  pop.appendChild(toggle("allow_rename", "Rename themselves"));
  pop.appendChild(toggle("allow_unmute", "Unmute themselves"));
  pop.appendChild(toggle("allow_video", "Start video"));
  pop.appendChild(toggle("reactions", "Send reactions"));
  pop.appendChild(item("Record", function () { set({ record: state("record") === "all" ? "host" : "all" }); },
    { on: state("record") === "all" }));
  pop.appendChild(sep());
  pop.appendChild(item(state("suspended") ? "Resume participant activities" : "Suspend participant activities", suspend,
    { danger: !state("suspended") }));
}

function suspend() {
  if (state("suspended")) { set({ suspended: false }, "Participants can talk, show video and share again"); return; }
  confirmBox("Suspend participant activities?",
    "Everyone's video, audio and screen sharing stop, and the meeting is locked.", "Suspend")
    .then(function (yes) { if (yes) set({ suspended: true, locked: true }); });
}

export function muteAll() {
  confirmBox("Mute everyone?", "Everyone except hosts will be muted.", "Mute all").then(function (yes) {
    if (!yes) return;
    act("mute_all", { allow_unmute: state("allow_unmute") !== false }).then(function () { toast("Everyone is muted"); }, toastError);
  });
}

export function hostMenu(pop) {
  pop.appendChild(item("Ask all to unmute", function () {
    act("ask", { what: "unmute" }).then(function () { toast("Asked everyone to unmute"); }, toastError);
  }));
  pop.appendChild(item("Lower all hands", function () { act("lower_hands").catch(toastError); }));
  pop.appendChild(item("Clear spotlight", function () { act("spotlight", { mode: "clear" }).catch(toastError); },
    { disabled: !(state("spotlight") || []).length }));
  pop.appendChild(sep());
  pop.appendChild(toggle("mute_on_entry", "Mute participants on entry"));
  pop.appendChild(toggle("allow_unmute", "Allow participants to unmute themselves"));
  pop.appendChild(toggle("allow_rename", "Allow participants to rename themselves"));
  pop.appendChild(toggle("sound_on_join", "Play a sound when someone joins or leaves"));
  pop.appendChild(toggle("show_count", "Show the number of participants"));
  pop.appendChild(toggle("locked", "Lock meeting"));
}

var securityBtn = document.getElementById("btn-security");
securityBtn.addEventListener("click", function (e) {
  e.stopPropagation();
  togglePop("pop-security", securityBtn, securityMenu);
});

on("meta", function () { securityBtn.hidden = !isHost(); });
