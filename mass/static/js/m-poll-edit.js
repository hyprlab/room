/* Writing a poll, for hosts: a title, anonymous or not, and questions with
 * one or several answers each (2 to 10 choices). Saved to the meeting, so
 * it is there the next time the meeting runs too. */
import { el, icon, post } from "./m-core.js";
import { button, actions } from "./m-poll-view.js";
import { formError } from "./dom.js";

var MAX_OPTIONS = 10;
var MAX_QUESTIONS = 25;

function input(value, placeholder, label) {
  var i = el("input");
  i.value = value || "";
  i.placeholder = placeholder;
  i.setAttribute("aria-label", label);
  i.maxLength = 200;
  return i;
}

function optionRow(list, value) {
  var row = el("div", "poll-edit-opt");
  var field = input(value, "Answer", "Answer");
  var drop = el("button", "iconbtn iconbtn--sm");
  drop.type = "button";
  drop.setAttribute("aria-label", "Remove answer");
  drop.appendChild(icon("close"));
  drop.addEventListener("click", function () { if (list.children.length > 2) row.remove(); });
  row.append(field, drop);
  list.appendChild(row);
}

function questionBlock(box, q) {
  q = q || { text: "", type: "single", options: ["", ""] };
  var block = el("div", "poll-edit-q");
  var head = el("div", "poll-edit-head");
  var text = input(q.text, "Question", "Question");
  text.maxLength = 500;
  var drop = el("button", "iconbtn iconbtn--sm");
  drop.type = "button";
  drop.setAttribute("aria-label", "Remove question");
  drop.appendChild(icon("delete"));
  drop.addEventListener("click", function () { if (box.children.length > 1) block.remove(); });
  head.append(text, drop);
  var kind = el("select");
  kind.setAttribute("aria-label", "Answer type");
  [["single", "One answer"], ["multi", "Several answers"]].forEach(function (k) {
    var opt = el("option", "", k[1]);
    opt.value = k[0];
    kind.appendChild(opt);
  });
  kind.value = q.type;
  var list = el("div", "poll-edit-opts");
  q.options.forEach(function (o) { optionRow(list, o); });
  var more = button("Add answer", "btn--ghost", function () {
    if (list.children.length < MAX_OPTIONS) optionRow(list, "");
  });
  block.append(head, kind, list, more);
  box.appendChild(block);
}

function read(form, box) {
  return {
    title: form.querySelector(".poll-edit-title").value.trim(),
    anonymous: form.querySelector(".poll-edit-anon input").checked,
    questions: Array.prototype.map.call(box.children, function (block) {
      return {
        text: block.querySelector(".poll-edit-head input").value.trim(),
        type: block.querySelector("select").value,
        options: Array.prototype.map.call(block.querySelectorAll(".poll-edit-opt input"), function (i) {
          return i.value.trim();
        }).filter(Boolean)
      };
    })
  };
}

// Fill container with the editor; done(poll) after saving, done(null) on cancel.
export function editPoll(container, poll, done) {
  container.textContent = "";
  var form = el("form", "poll-edit");
  var title = input(poll ? poll.title : "", "Poll title", "Poll title");
  title.className = "poll-edit-title";
  var anon = el("label", "check poll-edit-anon");
  var box = el("input");
  box.type = "checkbox";
  box.checked = !!(poll && poll.anonymous);
  anon.append(box, el("span", "", "Anonymous answers"));
  var questionsBox = el("div", "poll-edit-qs");
  (poll ? poll.questions : [null]).forEach(function (q) { questionBlock(questionsBox, q); });
  var error = el("p", "form-error");
  error.hidden = true;
  var save = el("button", "btn btn--primary btn--xs", "Save");
  save.type = "submit";
  form.append(title, anon, questionsBox,
    actions([button("Add question", "btn--ghost", function () {
      if (questionsBox.children.length < MAX_QUESTIONS) questionBlock(questionsBox, null);
    })]),
    error, actions([save, button("Cancel", "btn--ghost", function () { done(null); })]));
  form.addEventListener("submit", function (e) {
    e.preventDefault();
    var body = read(form, questionsBox);
    if (poll) body.id = poll.id;
    post("polls", body).then(function (r) { done(r.poll); }, function (err) { formError(error, err.message); });
  });
  container.appendChild(form);
  title.focus();
}
