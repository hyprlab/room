/* Drawing a poll: its results as bars, the questions as a form to answer,
 * and the small buttons the poll and room panels share. */
import { el } from "./m-core.js";

export function button(label, cls, fn) {
  var b = el("button", "btn btn--xs " + (cls || "btn--ghost"), label);
  b.type = "button";
  b.addEventListener("click", fn);
  return b;
}

export function actions(list) {
  var row = el("div", "row-actions");
  list.forEach(function (b) { if (b) row.appendChild(b); });
  return row;
}

var STATUS = { draft: "Not launched", open: "In progress", closed: "Ended", shared: "Results shared" };

export function statusChip(poll) {
  return el("span", "chip" + (poll.status === "open" ? "" : " chip--muted"), STATUS[poll.status] || poll.status);
}

function percent(count, voters) { return voters ? Math.round((count * 100) / voters) : 0; }

// For each question, each answer with its count and share of the voters.
export function results(poll) {
  var box = el("div", "poll-results");
  var counts = poll.results || [];
  box.appendChild(el("p", "hint", poll.voters + (poll.voters === 1 ? " person has" : " people have") + " answered"));
  poll.questions.forEach(function (q, qi) {
    var block = el("div", "poll-q");
    block.appendChild(el("p", "poll-q-text", (qi + 1) + ". " + q.text));
    q.options.forEach(function (option, oi) {
      var n = (counts[qi] || [])[oi] || 0;
      var row = el("div", "bar-result");
      var label = el("div", "bar-result-label");
      label.append(el("span", "", option), el("span", "bar-result-num", percent(n, poll.voters) + "% (" + n + ")"));
      var track = el("div", "bar-result-track");
      var fill = el("div", "bar-result-fill");
      fill.style.width = percent(n, poll.voters) + "%";
      track.appendChild(fill);
      row.append(label, track);
      block.appendChild(row);
    });
    box.appendChild(block);
  });
  return box;
}

// Who answered what, for a poll that isn't anonymous.
export function voters(poll) {
  var list = el("details", "poll-voters");
  list.appendChild(el("summary", "", "Answers by person"));
  (poll.votes || []).forEach(function (v) {
    var picked = v.answers.map(function (chosen, qi) {
      var q = poll.questions[qi];
      return (chosen || []).map(function (i) { return q ? q.options[i] : "?"; }).join(", ");
    }).join(" / ");
    list.appendChild(el("p", "poll-voter", v.name + ": " + picked));
  });
  if (!(poll.votes || []).length) list.appendChild(el("p", "hint", "No answers yet."));
  return list;
}

// The questions as radio buttons or checkboxes, with the given answers ticked.
export function questions(poll, form, mine) {
  poll.questions.forEach(function (q, qi) {
    var fieldset = el("fieldset", "poll-q");
    fieldset.appendChild(el("legend", "poll-q-text", (qi + 1) + ". " + q.text));
    if (q.type === "multi") fieldset.appendChild(el("p", "hint", "Choose all that apply."));
    q.options.forEach(function (option, oi) {
      var label = el("label", "poll-opt");
      var input = el("input");
      input.type = q.type === "multi" ? "checkbox" : "radio";
      input.name = "q" + qi;
      input.value = String(oi);
      input.checked = !!(mine && mine[qi] && mine[qi].indexOf(oi) !== -1);
      label.append(input, el("span", "", option));
      fieldset.appendChild(label);
    });
    form.appendChild(fieldset);
  });
}

// The ticked answers: one list of option numbers per question, or null if one is unanswered.
export function answers(poll, form) {
  var picked = poll.questions.map(function (_, qi) {
    return Array.prototype.map.call(form.querySelectorAll('input[name="q' + qi + '"]:checked'), function (i) {
      return parseInt(i.value, 10);
    });
  });
  return picked.every(function (list) { return list.length; }) ? picked : null;
}
