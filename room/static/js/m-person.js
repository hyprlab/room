/* The menu for one person, from their tile's "..." or their row in the
 * participants list, or a right-click on either: pin for anyone; my own
 * microphone, camera, hand and name; a private message for anyone else;
 * for a host, mute, ask, spotlight, roles, permissions, rename, the
 * waiting room and remove. */
import { M, on, emit, act, roleOf, isHost, participant, displayName, state } from "./m-core.js";
import { isMuted, hasVideo } from "./m-tiles.js";
import { togglePin } from "./m-layout.js";
import { menuAt, item, head, sep, confirmBox } from "./m-ui.js";
import { isOn } from "./m-media.js";
import { toggleMic, toggleCam } from "./m-toolbar.js";
import { openDialog } from "./dialogs.js";
import { pref, togglePref } from "./m-prefs.js";
import { toast, toastError } from "./toast.js";

function run(action, body, done) {
  return act(action, body).then(function (r) { if (done) toast(done); return r; }).catch(toastError);
}

export function rename(identity) {
  var p = participant(identity);
  document.getElementById("rename-target").value = identity;
  document.getElementById("rename-name").value = displayName(p);
  openDialog("dlg-rename");
}

// My own microphone and camera, as the toolbar's buttons turn them.
function myAvItems(pop) {
  var mic = isOn("mic"), cam = isOn("cam");
  pop.appendChild(item(mic ? "Mute" : "Unmute", toggleMic, { icon: mic ? "mic-off" : "mic" }));
  pop.appendChild(item(cam ? "Stop video" : "Start video", toggleCam, { icon: cam ? "video-off" : "video" }));
}

function selfItems(pop) {
  myAvItems(pop);
  var hand = !!(participant(M.me).attributes || {}).hand;
  pop.appendChild(item(hand ? "Lower hand" : "Raise hand", function () { emit("hand-toggle"); }, { icon: "hand" }));
  if (isHost() || state("allow_rename")) pop.appendChild(item("Rename", function () { rename(M.me); }, { icon: "edit" }));
  pop.appendChild(item("Hide self view", function () { togglePref("hide_self"); }, { on: !!pref("hide_self") }));
  if (!isHost()) pop.appendChild(item("Claim host", function () { openDialog("dlg-claim"); }, { icon: "crown" }));
}

function pinItem(pop, id) {
  var pinned = M.pins.indexOf(id) !== -1;
  pop.appendChild(item(pinned ? "Unpin" : "Pin", function () { togglePin(id); }, { icon: "pin" }));
}

function avItems(pop, id, p) {
  if (isMuted(p)) pop.appendChild(item("Ask to unmute", function () { run("ask", { target: id, what: "unmute" }, "Asked to unmute"); }, { icon: "mic" }));
  else pop.appendChild(item("Mute", function () { run("mute", { target: id }); }, { icon: "mic-off" }));
  if (hasVideo(p)) pop.appendChild(item("Stop video", function () { run("mute", { target: id, what: "video" }); }, { icon: "video-off" }));
  else pop.appendChild(item("Ask to start video", function () { run("ask", { target: id, what: "video" }, "Asked to start video"); }, { icon: "video" }));
}

function spotlightItems(pop, id) {
  var lit = (state("spotlight") || []).indexOf(id) !== -1;
  if (lit) pop.appendChild(item("Remove spotlight", function () { run("spotlight", { mode: "clear", target: id }); }, { icon: "spotlight" }));
  else {
    pop.appendChild(item("Spotlight for everyone", function () { run("spotlight", { mode: "replace", target: id }); }, { icon: "spotlight" }));
    if ((state("spotlight") || []).length) pop.appendChild(item("Add spotlight", function () { run("spotlight", { mode: "add", target: id }); }));
  }
}

function roleItems(pop, id) {
  var role = roleOf(id);
  if (roleOf(M.me) === "host") {
    pop.appendChild(item("Make host", function () {
      confirmBox("Make " + displayName(participant(id)) + " the host?", "You will become a co-host.", "Make host")
        .then(function (yes) { if (yes) run("role", { target: id, role: "host" }); });
    }, { icon: "crown" }));
    pop.appendChild(role === "cohost"
      ? item("Withdraw co-host", function () { run("role", { target: id, role: "attendee" }); })
      : item("Make co-host", function () { run("role", { target: id, role: "cohost" }); }));
  }
}

function permissionItems(pop, id, p) {
  var attrs = p.attributes || {};
  pop.appendChild(item("Allow to record", function () { run("allow", { target: id, what: "record", value: true }, "Allowed to record"); }));
  pop.appendChild(item("Allow to share screen", function () { run("allow", { target: id, what: "share", value: true }, "Allowed to share"); }));
  if (attrs.hand) pop.appendChild(item("Lower hand", function () { run("lower_hands", { target: id }); }, { icon: "hand" }));
}

function removeItems(pop, id) {
  var name = displayName(participant(id));
  pop.appendChild(item("Rename", function () { rename(id); }, { icon: "edit" }));
  pop.appendChild(item("Put in waiting room", function () { run("to_waiting", { target: id }, name + " is in the waiting room"); }, { icon: "clock" }));
  pop.appendChild(item("Remove", function () {
    confirmBox("Remove " + name + "?", "They won't be able to rejoin this meeting.", "Remove")
      .then(function (yes) { if (yes) run("remove", { target: id, block: true }, name + " was removed"); });
  }, { icon: "delete", danger: true }));
}

function hostItems(pop, id, p) {
  if (roleOf(id) === "host" && roleOf(M.me) !== "host") return;
  pop.appendChild(sep());
  avItems(pop, id, p);
  spotlightItems(pop, id);
  roleItems(pop, id);
  permissionItems(pop, id, p);
  pop.appendChild(sep());
  removeItems(pop, id);
}

export function personMenu(identity, anchor) {
  var p = participant(identity);
  if (!p) return;
  menuAt(anchor, function (pop) {
    pop.appendChild(head(displayName(p)));
    pinItem(pop, identity);
    if (identity === M.me) { selfItems(pop); return; }
    pop.appendChild(item("Message privately", function () { emit("chat-to", identity); }, { icon: "chat" }));
    if (isHost()) hostItems(pop, identity, p);
  });
}

on("person-menu", function (e) { personMenu(e.identity, e.anchor); });

document.getElementById("rename-form").addEventListener("submit", function (e) {
  e.preventDefault();
  var target = document.getElementById("rename-target").value;
  var name = document.getElementById("rename-name").value.trim();
  act("rename", { target: target === M.me ? "" : target, name: name }).then(function () {
    document.getElementById("dlg-rename").close();
  }).catch(function (err) {
    var box = document.getElementById("rename-error");
    box.textContent = err.message;
    box.hidden = false;
  });
});

document.getElementById("claim-form").addEventListener("submit", function (e) {
  e.preventDefault();
  act("claim_host", { key: document.getElementById("claim-key").value.trim() }).then(function () {
    document.getElementById("dlg-claim").close();
    toast("You are now the host.");
  }).catch(function (err) {
    var box = document.getElementById("claim-error");
    box.textContent = err.message;
    box.hidden = false;
  });
});
