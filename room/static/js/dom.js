/* Small page helpers more than one module needs. */

export function prefersReducedMotion() {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function openDialogElement() {
  return document.querySelector("dialog[open]");
}

// A key press that is the app's to handle: not typed into a field, and not
// part of a browser or system shortcut.
export function plainKey(e) {
  var typing = /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName) || e.target.isContentEditable;
  return !(typing || e.ctrlKey || e.metaKey || e.altKey);
}

// An inline form error: shown with a message, hidden without one.
export function formError(el, message) {
  el.textContent = message || "";
  el.hidden = !message;
}

// Hands the person `blob` as a file named `name`, as a download.
export function saveBlob(blob, name) {
  var a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(function () { URL.revokeObjectURL(a.href); }, 1000);
}
