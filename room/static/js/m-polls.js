/* Polls in the meeting. Hosts write, launch, end and share them from the
 * Polls panel and watch the answers come in. Everyone else gets a launched
 * poll as a dialog to answer, and the results when the host shares them. */
import { M, on, el, post, fetchJson, isHost, state } from "./m-core.js";
import { openDialog, closeDialog } from "./dialogs.js";
import { openPanel } from "./m-ui.js";
import { button, actions, statusChip, results, voters, questions, answers } from "./m-poll-view.js";
import { editPoll } from "./m-poll-edit.js";
import { toast, toastError } from "./toast.js";

var sec = document.getElementById("sec-polls");
var dialog = document.getElementById("dlg-poll");
var form = document.getElementById("poll-form");
var polls = new Map();     // id -> poll
var shownId = null;        // the poll in the dialog
var answered = {};         // id -> true once I answered it
var editing = false;

var scroll = el("div", "panel-scroll");
var foot = el("div", "panel-foot");
sec.append(scroll, foot);

function off() { return state("polls") === false && !isHost(); }

function step(poll, name) {
  return post("polls/" + poll.id + "/" + name).then(function (r) {
    if (r.poll) polls.set(r.poll.id, r.poll);
    if (name === "delete") polls.delete(poll.id);
    draw();
  }).catch(toastError);
}

function hostButtons(poll) {
  var open = poll.status === "open";
  return actions([
    open ? button("End poll", "btn--danger", function () { step(poll, "end"); })
      : button(poll.status === "draft" ? "Launch" : "Relaunch", "btn--primary", function () { step(poll, "launch"); }),
    poll.status === "closed" ? button("Share results", "", function () { step(poll, "share"); }) : null,
    poll.status === "shared" ? button("Stop sharing", "", function () { step(poll, "unshare"); }) : null,
    open ? null : button("Edit", "", function () { edit(poll); }),
    open ? null : button("Delete", "", function () { step(poll, "delete"); })
  ]);
}

function card(poll) {
  var box = el("div", "card-lite poll-card");
  var head = el("div", "poll-card-head");
  head.append(el("h4", "", poll.title), statusChip(poll));
  box.appendChild(head);
  box.appendChild(el("p", "hint", poll.questions.length + (poll.questions.length === 1 ? " question" : " questions") +
    (poll.anonymous ? ", anonymous" : "")));
  if (isHost()) hostBody(box, poll);
  else guestBody(box, poll);
  return box;
}

function hostBody(box, poll) {
  if (poll.status !== "draft") {
    box.appendChild(results(poll));
    if (!poll.anonymous) box.appendChild(voters(poll));
  }
  box.appendChild(hostButtons(poll));
}

function guestBody(box, poll) {
  if (poll.status === "shared" && poll.results) box.appendChild(results(poll));
  else if (poll.status === "open") {
    box.appendChild(actions([button(answered[poll.id] ? "Change my answers" : "Answer", "btn--primary",
      function () { answer(poll); })]));
  }
}

function edit(poll) {
  editing = true;
  foot.hidden = true;
  editPoll(scroll, poll, function (saved) {
    editing = false;
    if (saved) polls.set(saved.id, saved);
    draw();
  });
}

function draw() {
  if (editing) return;
  scroll.textContent = "";
  foot.textContent = "";
  foot.hidden = !isHost();
  if (off()) { scroll.appendChild(el("p", "panel-empty", "The host has turned polls off.")); return; }
  var list = Array.from(polls.values()).filter(function (p) { return isHost() || p.status === "open" || p.status === "shared"; });
  if (!list.length) {
    scroll.appendChild(el("p", "panel-empty", isHost() ? "No polls yet. Write one, then launch it when you're ready."
      : "No polls right now."));
  }
  list.forEach(function (p) { scroll.appendChild(card(p)); });
  if (isHost()) foot.appendChild(button("New poll", "btn--primary", function () { edit(null); }));
}

// ———— answering ————

function thanks(poll) {
  form.textContent = "";
  form.appendChild(el("p", "lobby-title", "Thanks, your answers are in."));
  form.appendChild(el("p", "hint", "If the host shares the results, they will show here."));
  form.appendChild(actions([button("Close", "btn--primary", function () { closeDialog(dialog); })]));
  document.getElementById("poll-title").textContent = poll.title;
}

function answer(poll) {
  shownId = poll.id;
  form.textContent = "";
  document.getElementById("poll-title").textContent = poll.title;
  if (poll.anonymous) form.appendChild(el("p", "hint", "Your answers are anonymous."));
  questions(poll, form, poll.mine);
  var error = el("p", "form-error");
  error.hidden = true;
  var submit = el("button", "btn btn--primary btn--block", "Submit");
  submit.type = "submit";
  form.append(error, submit);
  if (!dialog.open) openDialog("dlg-poll");
}

function showResults(poll) {
  shownId = poll.id;
  form.textContent = "";
  document.getElementById("poll-title").textContent = poll.title + ": results";
  form.appendChild(results(poll));
  form.appendChild(actions([button("Close", "btn--primary", function () { closeDialog(dialog); })]));
  if (!dialog.open) openDialog("dlg-poll");
}

form.addEventListener("submit", function (e) {
  e.preventDefault();
  var poll = polls.get(shownId);
  if (!poll) return;
  var picked = answers(poll, form);
  if (!picked) {
    var error = form.querySelector(".form-error");
    error.textContent = "Answer every question.";
    error.hidden = false;
    return;
  }
  post("polls/" + poll.id + "/vote", { answers: picked }).then(function () {
    answered[poll.id] = true;
    poll.mine = picked;
    thanks(poll);
    draw();
  }).catch(toastError);
});

// What a participant sees when a poll changes.
function arrived(poll) {
  var before = polls.get(poll.id);
  polls.set(poll.id, Object.assign({}, poll, { mine: before && before.mine }));
  if (off()) return;
  var launched = poll.status === "open" && (!before || before.status !== "open");
  if (launched) {
    answered[poll.id] = false;
    polls.get(poll.id).mine = null;
    answer(polls.get(poll.id));
  } else if (poll.status === "shared") showResults(poll);
  else if (poll.status === "closed") ended(poll);
}

function ended(poll) {
  if (!dialog.open || shownId !== poll.id) return;
  closeDialog(dialog);
  if (!answered[poll.id]) toast("The poll has ended.");
}

on("poll", function (data) {
  var hostCopy = data.type === "poll_results";
  if (isHost() !== hostCopy) return;   // hosts take the copy with the answers
  if (hostCopy) polls.set(data.poll.id, data.poll);
  else arrived(data.poll);
  draw();
});

function load() {
  if (off()) { polls.clear(); draw(); return; }
  fetchJson("polls").then(function (r) {
    polls.clear();
    r.polls.forEach(function (p) { polls.set(p.id, p); });
    draw();
    if (isHost()) return;
    r.polls.forEach(function (p) {
      if (p.status === "open" && !p.mine) answer(p);
      if (p.mine) answered[p.id] = true;
    });
  }).catch(function () {});
}

on("connected", load);
on("panel", function (name) { if (name === "polls") draw(); });
on("meta", function () { if (M.panel === "polls") draw(); });
on("open-polls", function () { openPanel("polls"); });
