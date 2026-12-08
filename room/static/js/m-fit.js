/* The film or shared screen as large as fits its frame at its own shape,
 * centered, the rest black. Sized here rather than left to object-fit,
 * which a phone's browser can apply late to a live stream, leaving the
 * picture stretched or hanging off the frame's foot. m-annotate.js lays its
 * canvas over the same rectangle. */

var frame = document.getElementById("share-frame");

/* Where a picture vw by vh shows in a frame fw by fh. */
export function fitRect(fw, fh, vw, vh) {
  var scale = Math.min(fw / vw, fh / vh);
  var w = vw * scale, h = vh * scale;
  return { left: (fw - w) / 2, top: (fh - h) / 2, width: w, height: h };
}

function fit(video) {
  if (!video.videoWidth || !video.videoHeight) return;
  var r = fitRect(frame.clientWidth, frame.clientHeight, video.videoWidth, video.videoHeight);
  ["left", "top", "width", "height"].forEach(function (k) { video.style[k] = r[k] + "px"; });
}

function fitAll() { frame.querySelectorAll("video").forEach(fit); }

if (frame) {
  new ResizeObserver(fitAll).observe(frame);
  new MutationObserver(fitAll).observe(frame, { childList: true, subtree: true });
  // A stream's size is known once it plays, and can change while it does.
  ["loadedmetadata", "resize"].forEach(function (name) {
    frame.addEventListener(name, function (e) { if (e.target.tagName === "VIDEO") fit(e.target); }, true);
  });
}
