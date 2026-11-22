/* Copying text, on HTTPS and off it: the Clipboard API needs a secure page,
 * so a LAN address over plain HTTP falls back to a hidden text area. */
import { toast, toastError } from "./toast.js";

function fallback(text) {
  var area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.style.position = "fixed";
  area.style.opacity = "0";
  document.body.appendChild(area);
  area.select();
  var ok = false;
  try { ok = document.execCommand("copy"); } catch (_) {}
  area.remove();
  return ok ? Promise.resolve() : Promise.reject(new Error("Copying isn't allowed here. Select the text and copy it."));
}

export function copyText(text, done) {
  var copied = navigator.clipboard && window.isSecureContext
    ? navigator.clipboard.writeText(text).catch(function () { return fallback(text); })
    : fallback(text);
  return copied.then(function () { toast(done || "Copied"); }).catch(toastError);
}
