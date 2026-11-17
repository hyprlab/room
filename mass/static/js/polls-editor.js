/* A meeting's polls, written before the meeting on its page: the list, and
 * one dialog to write or change a poll. Launching happens in the meeting. */
import { api, get } from "./api.js";
import { openDialog } from "./dialogs.js";
import { formError } from "./dom.js";
import { toast, toastError } from "./toast.js";

var editor = document.getElementById("polls-editor");
var form = document.getElementById("poll-form");
var base = editor ? "/meetings/" + editor.getAttribute("data-meeting-id") + "/polls" : "";
var polls = [];

function $(id) { return document.getElementById(id); }

function addQuestion(q) {
  var node = $("pf-question").content.firstElementChild.cloneNode(true);
  node.querySelector(".poll-q-text").value = (q && q.text) || "";
  node.querySelector(".poll-q-type").value = (q && q.type) || "single";
  node.querySelector(".poll-q-options").value = ((q && q.options) || []).join("\n");
  node.querySelector(".poll-q-remove").addEventListener("click", function () { node.remove(); });
  $("pf-questions").appendChild(node);
}

function edit(poll) {
  $("pf-id").value = poll ? poll.id : "";
  $("pf-title").value = poll ? poll.title : "";
  $("pf-anonymous").checked = !!(poll && poll.anonymous);
  $("pf-questions").innerHTML = "";
  (poll ? poll.questions : [null]).forEach(addQuestion);
  $("poll-modal-title").textContent = poll ? "Edit poll" : "New poll";
  formError($("pf-error"), null);
  openDialog("poll-modal");
}

function row(poll) {
  var li = document.createElement("li");
  li.className = "manage-item";
  var meta = document.createElement("div");
  meta.className = "manage-meta";
  var title = document.createElement("span");
  title.className = "manage-title";
  title.textContent = poll.title;
  var sub = document.createElement("span");
  sub.className = "manage-sub";
  sub.textContent = poll.questions.length + (poll.questions.length === 1 ? " question" : " questions") +
    (poll.anonymous ? " · anonymous" : "");
  meta.append(title, sub);
  li.append(meta, button("Edit", function () { edit(poll); }), button("Delete", function () { remove(poll); }));
  return li;
}

function button(label, fn) {
  var btn = document.createElement("button");
  btn.className = "btn btn--ghost btn--xs";
  btn.textContent = label;
  btn.addEventListener("click", fn);
  return btn;
}

function render() {
  $("poll-list").replaceChildren.apply($("poll-list"), polls.map(row));
  $("poll-empty").hidden = polls.length > 0;
}

function load() {
  return get(base).then(function (data) { polls = data.polls; render(); }).catch(toastError);
}

function remove(poll) {
  if (!confirm('Delete the poll "' + poll.title + '"?')) return;
  api(base + "/" + poll.id + "/delete").then(function () { toast("Poll deleted"); load(); }).catch(toastError);
}

function collect() {
  return {
    id: $("pf-id").value ? parseInt($("pf-id").value, 10) : null,
    title: $("pf-title").value,
    anonymous: $("pf-anonymous").checked,
    questions: Array.prototype.map.call($("pf-questions").children, function (li) {
      return {
        text: li.querySelector(".poll-q-text").value,
        type: li.querySelector(".poll-q-type").value,
        options: li.querySelector(".poll-q-options").value.split("\n")
      };
    })
  };
}

if (editor && form) {
  $("poll-new").addEventListener("click", function () { edit(null); });
  $("pf-add-question").addEventListener("click", function () { addQuestion(null); });
  form.addEventListener("submit", function (e) {
    e.preventDefault();
    api(base, collect()).then(function () {
      $("poll-modal").close();
      toast("Poll saved");
      load();
    }).catch(function (err) { formError($("pf-error"), err.message); });
  });
  load();
}
