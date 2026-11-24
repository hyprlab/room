/* The way in: a tunnel walled with video tiles, some with a person in them,
 * rushing past faster and faster toward the light at its end, drawn by one
 * WebGL fragment shader in the accent color, its colors splitting with the
 * speed. startWarp(layer) runs it on the layer's canvas and returns
 * { flood, stop }: flood() fills the tunnel with the light. Without WebGL
 * the layer shows a still glow instead (.is-flat in signin.css). */

var VERTEX = "attribute vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }";

var FRAGMENT = `
precision highp float;
uniform vec2 res;
uniform float time;
uniform float flood;
uniform vec3 accent;

const float TAU = 6.2831853;
const float COLS = 16.0;
const vec3 BASE = vec3(0.106, 0.129, 0.157);  // #1B2128, the tunnel's dark

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

float box(vec2 p, vec2 size, float r) {
  vec2 q = abs(p) - size + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float fill(float d, float soft) { return 1.0 - smoothstep(-soft, soft, d); }

// One tile of the gallery: its frame, its picture, and when its camera is
// on, a person.
vec3 tile(vec2 f, float h, float flicker) {
  float frame = box(f, vec2(0.42, 0.36), 0.1);
  float inside = fill(frame, 0.015);
  float edge = fill(abs(frame), 0.03);
  float on = step(0.4, h);
  float head = fill(length(f - vec2(0.0, 0.06)) - 0.1, 0.012);
  float body = fill(length((f - vec2(0.0, -0.32)) * vec2(1.0, 1.6)) - 0.24, 0.012);
  float person = max(head, body) * inside * on;
  vec3 picture = mix(vec3(0.06, 0.07, 0.09), accent * 0.3, 0.5 + f.y) * inside * (0.3 + 0.7 * on);
  vec3 col = mix(picture, accent * 0.85, person * 0.7);
  return col + accent * edge * (0.45 + 0.55 * flicker);
}

vec3 tunnel(vec2 uv, float travel) {
  float r = length(uv);
  float depth = 0.3 / max(r, 0.001);
  vec2 g = vec2(atan(uv.y, uv.x) / TAU * COLS, (depth + travel) * 2.4);
  vec2 id = vec2(mod(floor(g.x), COLS), floor(g.y));
  float h = hash(id);
  float flicker = 0.5 + 0.5 * sin(time * 9.0 + h * 50.0);
  return tile(fract(g) - 0.5, h, flicker) * exp(-depth * 0.3);
}

void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * res) / res.y;
  float t = time;
  float spin = 0.16 * t * t;
  uv = mat2(cos(spin), -sin(spin), sin(spin), cos(spin)) * uv;
  float travel = 0.6 * t + 0.5 * t * t * t;
  float split = 0.006 + 0.012 * t + 0.04 * flood;
  vec3 col = vec3(
    tunnel(uv * (1.0 + split), travel).r,
    tunnel(uv, travel).g,
    tunnel(uv * (1.0 - split), travel).b);
  float r = length(uv);
  float reach = 0.012 + 0.02 * t;
  float glow = reach / (r * r + reach);
  col += accent * glow + pow(glow, 5.0) * 0.5;
  col = mix(col, accent, fill(r - flood * 1.4, 0.25) * step(0.001, flood));
  col *= 1.0 - 0.3 * r * r;
  col = 1.0 - (1.0 - BASE) * (1.0 - min(col, 1.0));  // lit over the slate
  gl_FragColor = vec4(col, 1.0);
}`;

function shader(gl, type, source) {
  var s = gl.createShader(type);
  gl.shaderSource(s, source);
  gl.compileShader(s);
  return gl.getShaderParameter(s, gl.COMPILE_STATUS) ? s : null;
}

function program(gl) {
  var vs = shader(gl, gl.VERTEX_SHADER, VERTEX), fs = shader(gl, gl.FRAGMENT_SHADER, FRAGMENT);
  if (!vs || !fs) return null;
  var p = gl.createProgram();
  gl.attachShader(p, vs);
  gl.attachShader(p, fs);
  gl.linkProgram(p);
  return gl.getProgramParameter(p, gl.LINK_STATUS) ? p : null;
}

// The theme's accent as 0..1 channels; "#F7DF1E" or "#FD0".
function accentColor() {
  var hex = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim().replace("#", "");
  if (hex.length === 3) hex = hex.replace(/./g, "$&$&");
  var n = parseInt(hex, 16);
  if (hex.length !== 6 || isNaN(n)) return [1, 0.84, 0.04];
  return [(n >> 16 & 255) / 255, (n >> 8 & 255) / 255, (n & 255) / 255];
}

function setUp(gl, p, canvas) {
  gl.useProgram(p);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  var at = gl.getAttribLocation(p, "p");
  gl.enableVertexAttribArray(at);
  gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.uniform2f(gl.getUniformLocation(p, "res"), canvas.width, canvas.height);
  gl.uniform3fv(gl.getUniformLocation(p, "accent"), accentColor());
  return { time: gl.getUniformLocation(p, "time"), flood: gl.getUniformLocation(p, "flood") };
}

export function startWarp(layer) {
  var canvas = layer.querySelector("canvas");
  var gl = canvas.getContext("webgl", { alpha: false, antialias: false, powerPreference: "high-performance" });
  var p = gl && program(gl);
  if (!p) {
    layer.classList.add("is-flat");
    return { flood: function () {}, stop: function () {} };
  }
  // Three-quarter resolution: the tunnel is soft and moving, and it must
  // hold its frame rate on a laptop's integrated graphics.
  var scale = Math.min(window.devicePixelRatio || 1, 2) * 0.75;
  canvas.width = Math.round(layer.clientWidth * scale);
  canvas.height = Math.round(layer.clientHeight * scale);
  var u = setUp(gl, p, canvas);
  var start = performance.now(), floodAt = 0, running = true;
  function frame(now) {
    if (!running) return;
    gl.uniform1f(u.time, (now - start) / 1000);
    gl.uniform1f(u.flood, floodAt ? Math.min(1, (now - floodAt) / 500) : 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
  return {
    flood: function () { floodAt = performance.now(); },
    stop: function () { running = false; }
  };
}
