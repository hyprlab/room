/* The sign-in page. The form posts in the background: a refusal shows its
 * message in place, and an accepted sign-in plays the way in (the halves
 * swing open on the tunnel of signin-warp.js, the logo lands in its light)
 * before the next page, which fades up (base.html, "room-arrive"). With
 * reduced motion, or a refusal this page can't show, it signs in the plain
 * way. The way in is off for now (WAY_IN): an accepted sign-in goes straight
 * to the next page. Also writes the listed meetings' times in the visitor's
 * timezone. */
import { prefersReducedMotion } from "./dom.js";
import { startWarp } from "./signin-warp.js";

var root = document.getElementById("signin");
var form = root && root.querySelector("form[data-signin]");
var warp = null;
// The way in after a sign-in; true plays it again.
var WAY_IN = false;

function localTimes() {
  root.querySelectorAll("[data-local-time]").forEach(function (el) {
    var when = new Date(el.getAttribute("datetime"));
    if (isNaN(when)) return;
    el.querySelector(".mrow-day").textContent =
      when.toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" });
    el.querySelector(".mrow-time").textContent =
      when.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
  });
}

function busy(on) {
  var btn = form.querySelector("[type=submit]");
  btn.disabled = on;
  btn.setAttribute("aria-busy", on ? "true" : "false");
}

function plainSubmit() {
  HTMLFormElement.prototype.submit.call(form);
}

// The page the server answered a refusal with: take its messages, and ask
// for a new challenge, since Turnstile's answer counts once.
function refused(html) {
  var answer = new DOMParser().parseFromString(html, "text/html");
  var messages = answer.getElementById("signin-flashes");
  if (!messages || !messages.children.length) return plainSubmit();
  var shown = document.getElementById("signin-flashes");
  shown.textContent = "";
  Array.prototype.forEach.call(messages.children, function (n) { shown.appendChild(document.importNode(n, true)); });
  if (window.turnstile) window.turnstile.reset();
  var password = form.querySelector('[name="password"]');
  password.value = "";
  busy(false);
  password.focus();
}

function leave(url) {
  if (!WAY_IN) return location.assign(url);
  root.classList.add("is-leaving");
  warp = startWarp(root.querySelector(".signin-warp"));
  setTimeout(function () { warp.flood(); }, 1300);
  setTimeout(function () { root.classList.add("is-done"); }, 1650);
  setTimeout(function () {
    try { sessionStorage.setItem("room-arrive", "1"); } catch (e) { /* storage off: no fade */ }
    location.assign(url);
  }, 2050);
}

if (root) localTimes();

if (form) {
  form.addEventListener("submit", function (e) {
    if (prefersReducedMotion() || !window.fetch) return;
    e.preventDefault();
    var data = new FormData(form);
    busy(true);
    fetch(form.action, { method: "POST", body: data, credentials: "same-origin" }).then(function (resp) {
      if (resp.ok && new URL(resp.url).pathname !== location.pathname) return leave(resp.url);
      return resp.text().then(refused);
    }).catch(plainSubmit);
  });

  // Back to this page from the next one: shut again, ready to use.
  window.addEventListener("pageshow", function (e) {
    if (!e.persisted) return;
    if (warp) warp.stop();
    root.classList.remove("is-leaving", "is-done");
    busy(false);
  });
}
