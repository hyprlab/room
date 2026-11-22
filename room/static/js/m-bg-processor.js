/* The camera's processor: finds the person in each frame (MediaPipe's
 * selfie segmenter, vendored in static/vendor/mediapipe) and draws them over
 * a blurred or replaced background, with the low-light lift applied to the
 * picture. It plugs into LiveKit's LocalVideoTrack.setProcessor(), which
 * sends processedTrack in place of the camera's own track.
 *
 * Frames are paced by a tiny worker's timer rather than animation frames,
 * so the picture keeps moving while the meeting tab is in the background. */
var BASE = "/static/vendor/mediapipe/";
var LIFT = "brightness(1.28) contrast(1.06) saturate(1.06)";
var segmenter = null;   // a promise, shared by every processor

export function loadSegmenter() {
  if (segmenter) return segmenter;
  segmenter = import(BASE + "vision_bundle.mjs").then(function (vision) {
    return vision.FilesetResolver.forVisionTasks(BASE + "wasm").then(function (files) {
      var options = function (delegate) {
        return {
          baseOptions: { modelAssetPath: BASE + "selfie_segmenter.tflite", delegate: delegate },
          runningMode: "VIDEO", outputCategoryMask: false, outputConfidenceMasks: true
        };
      };
      // The CPU path: the mask is read every frame, and reading it back from
      // the GPU costs more than the small model takes to run on the CPU.
      return vision.ImageSegmenter.createFromOptions(files, options("CPU"));
    });
  });
  segmenter.catch(function () { segmenter = null; });
  return segmenter;
}

function ticker(fps) {
  var src = "setInterval(function(){postMessage(0)}," + Math.round(1000 / fps) + ");";
  var worker = new Worker(URL.createObjectURL(new Blob([src], { type: "text/javascript" })));
  return worker;
}

function canvas(w, h) {
  var c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  return c;
}

// Confidence (0..1 per pixel) into a canvas's alpha channel.
function maskInto(mask, target) {
  var w = mask.width, h = mask.height;
  if (target.width !== w || target.height !== h) { target.width = w; target.height = h; }
  var data = mask.getAsFloat32Array();
  var g = target.getContext("2d");
  var image = g.createImageData(w, h);
  for (var i = 0; i < data.length; i++) image.data[i * 4 + 3] = data[i] * 255;
  g.putImageData(image, 0, 0);
}

function drawCover(g, image, w, h) {
  var iw = image.naturalWidth || image.width, ih = image.naturalHeight || image.height;
  var scale = Math.max(w / iw, h / ih);
  g.drawImage(image, (w - iw * scale) / 2, (h - ih * scale) / 2, iw * scale, ih * scale);
}

function fit(s) {
  var w = s.source.videoWidth || 640, h = s.source.videoHeight || 360;
  if (s.out.width !== w || s.out.height !== h) { s.out.width = s.person.width = w; s.out.height = s.person.height = h; }
  return [w, h];
}

function background(s, g, w, h) {
  var o = s.opts;
  if (o.mode === "image" && o.image && o.image.complete) { drawCover(g, o.image, w, h); return; }
  g.filter = "blur(" + (o.blur || 10) + "px)" + (o.lowLight ? " " + LIFT : "");
  g.drawImage(s.source, 0, 0, w, h);
  g.filter = "none";
}

// The person, cut out by the mask, on a canvas of their own.
function cutOut(s, w, h, lift) {
  var result = s.model.segmentForVideo(s.source, performance.now());
  var mask = result.confidenceMasks && result.confidenceMasks[0];
  if (mask) { maskInto(mask, s.mask); mask.close(); }
  var p = s.person.getContext("2d");
  p.globalCompositeOperation = "source-over";
  p.filter = lift;
  p.drawImage(s.source, 0, 0, w, h);
  p.filter = "blur(2px)";
  p.globalCompositeOperation = "destination-in";
  p.drawImage(s.mask, 0, 0, w, h);
  p.filter = "none";
}

function frame(s) {
  if (!s.source || s.source.readyState < 2) return;
  var wh = fit(s), w = wh[0], h = wh[1];
  var g = s.out.getContext("2d");
  var lift = s.opts.lowLight ? LIFT : "none";
  if (s.opts.mode === "none" || !s.model) {
    g.filter = lift;
    g.drawImage(s.source, 0, 0, w, h);
    g.filter = "none";
    return;
  }
  cutOut(s, w, h, lift);
  background(s, g, w, h);
  g.drawImage(s.person, 0, 0);
}

// Ticks queue up while a slow frame runs; drop the ones that arrive late
// instead of drawing them all back to back.
function tick(s) {
  var now = performance.now();
  if (now - (s.last || 0) < 500 / (s.opts.fps || 25)) return;
  try { frame(s); } catch (err) { console.error("[room] background", err); }
  s.last = performance.now();
}

function useModel(s) {
  if (s.opts.mode === "none") return Promise.resolve();
  return loadSegmenter().then(function (m) { s.model = m; });
}

// options: {mode: "none"|"blur"|"image", blur: px, image: <img>, lowLight: bool, fps}
export function makeProcessor(options) {
  var s = { opts: Object.assign({}, options), source: null, out: null, person: null, mask: canvas(256, 256), worker: null, model: null };
  var self = { name: "room-background", processedTrack: undefined };
  self.init = function (init) {
    s.source = init.element;
    s.out = canvas(640, 360);
    s.person = canvas(640, 360);
    self.processedTrack = s.out.captureStream(s.opts.fps || 25).getVideoTracks()[0];
    s.worker = ticker(s.opts.fps || 25);
    s.worker.onmessage = function () { tick(s); };
    return useModel(s);
  };
  self.restart = function (init) { s.source = init.element; return Promise.resolve(); };
  self.destroy = function () {
    if (s.worker) s.worker.terminate();
    s.worker = null;
    if (self.processedTrack) self.processedTrack.stop();
    return Promise.resolve();
  };
  // Change the effect without swapping the processor out.
  self.update = function (next) {
    s.opts = Object.assign({}, s.opts, next);
    return useModel(s);
  };
  return self;
}
