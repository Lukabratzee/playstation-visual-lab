import { VERTEX, FRAGMENT } from './shaders.js';
import { AudioEngine } from './audio.js';
import { formatTime } from './analysis.js';

/**
 * Seven ORIGINAL, unvalidated visual studies. The names marked 'study' are
 * broad research labels, not a claim that every PSP firmware effect is present.
 * Future: replace this array with a versioned catalogue from reference capture.
 */
const SCENES = [
  { id: 0, system: 'PS3', name: 'XMB Waves', icon: '≈', subtitle: 'Silk ribbons + particles', description: 'Layered translucent ribbons and drifting sparkles; a first visual approximation.' },
  { id: 1, system: 'PS3', name: 'Gaia / Earth', icon: '◉', subtitle: 'Planet + atmosphere', description: 'A procedural rotating globe and atmosphere study, without original Earth textures.' },
  { id: 2, system: 'PS3', name: 'Canyon', icon: '⌁', subtitle: 'Abstract geometry', description: 'Geometric moving corridors inspired by the PS3 Canyon visualiser.' },
  { id: 3, system: 'PSP', name: 'XMB Waves', icon: '≈', subtitle: 'PSP menu background', description: 'A lightweight study of the PSP’s translucent flowing wave background.' },
  { id: 4, system: 'PSP', name: 'Spectrum Study', icon: '◌', subtitle: 'Visual Player study', description: 'An audio-reactive radial effect; exact PSP firmware variant not yet verified.' },
  { id: 5, system: 'PSP', name: 'Water Ripple Study', icon: '◉', subtitle: 'Visual Player study', description: 'A water-ripple procedural study pending emulator-based fidelity testing.' },
  { id: 6, system: 'PSP', name: 'Particles Study', icon: '⁙', subtitle: 'Visual Player study', description: 'A glowing particle study pending a complete PSP visualiser inventory.' }
];

const $ = id => document.getElementById(id);
const canvas = $('gl-canvas');
const gl = canvas.getContext('webgl2', { alpha:false, antialias:false, preserveDrawingBuffer:false, powerPreference:'high-performance' });
if (!gl) {
  $('scene-description').textContent = 'WebGL2 is required. Try a recent Chrome, Safari or Firefox browser.';
  throw new Error('WebGL2 unavailable');
}

/** Compile and link separate vertex and fragment shaders with readable errors. */
function compile(type, source) {
  const shader = gl.createShader(type);
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const error = gl.getShaderInfoLog(shader);
    gl.deleteShader(shader);
    throw new Error(`GLSL compile failed: ${error}`);
  }
  return shader;
}
function makeProgram() {
  const program = gl.createProgram();
  const vert = compile(gl.VERTEX_SHADER, VERTEX);
  const frag = compile(gl.FRAGMENT_SHADER, FRAGMENT);
  gl.attachShader(program, vert);
  gl.attachShader(program, frag);
  gl.linkProgram(program);
  gl.deleteShader(vert); gl.deleteShader(frag);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    throw new Error(`GLSL link failed: ${gl.getProgramInfoLog(program)}`);
  }
  return program;
}
const program = makeProgram();
const loc = Object.fromEntries(['u_resolution','u_time','u_audio','u_reactivity','u_intensity','u_hue','u_authentic','u_mode'].map(name => [name, gl.getUniformLocation(program, name)]));
const vao = gl.createVertexArray();

autoResize();
new ResizeObserver(autoResize).observe(canvas);
function autoResize() {
  // Use effective device pixel ratio, capped to protect smaller / older GPUs.
  const r = canvas.getBoundingClientRect();
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const width = Math.max(1, Math.round(r.width * dpr));
  const height = Math.max(1, Math.round(r.height * dpr));
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width; canvas.height = height;
  }
}

let system = 'PS3';
let current = SCENES[0];
let timeStart = performance.now();
let lastFrame = timeStart;
let frameSum = 0, frameCounter = 0;
const player = $('audio-player');
const audio = new AudioEngine(player, msg => {
  $('playback-status').textContent = msg;
  $('audio-note').textContent = msg;
});

function switchScene(scene) {
  current = scene;
  system = scene.system;
  $('scene-title').textContent = scene.name;
  $('scene-description').textContent = scene.description;
  $('scene-kind').textContent = `PLAYSTATION ${scene.system === 'PS3' ? '3' : 'PORTABLE'} · UNVALIDATED STUDY`;
  $('hud-system').textContent = scene.system;
  renderList();
}
function renderList() {
  $('tab-ps3').classList.toggle('active', system === 'PS3');
  $('tab-psp').classList.toggle('active', system === 'PSP');
  $('tab-ps3').setAttribute('aria-selected', String(system === 'PS3'));
  $('tab-psp').setAttribute('aria-selected', String(system === 'PSP'));
  $('scene-list').replaceChildren(...SCENES.filter(s => s.system === system).map(scene => {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = `scene-option ${scene.id === current.id ? 'active' : ''}`;
    button.innerHTML = `<span class="scene-glyph"></span><span class="scene-text"><strong></strong><small></small></span>`;
    button.querySelector('.scene-glyph').textContent = scene.icon;
    button.querySelector('strong').textContent = scene.name;
    button.querySelector('small').textContent = scene.subtitle;
    button.addEventListener('click', () => switchScene(scene));
    return button;
  }));
}
$('tab-ps3').onclick = () => switchScene(SCENES[0]);
$('tab-psp').onclick = () => switchScene(SCENES[3]);
renderList();

function getSlider(id, factor=1) { return Number($(id).value) * factor; }
for (const id of ['reactive','intensity','hue']) {
  $(id).addEventListener('input', () => {
    $(`${id}-value`).textContent = `${$(id).value}${id === 'hue' ? '°' : '%'}`;
  });
}
$('audio-file').addEventListener('change', async e => {
  const file = e.target.files?.[0];
  if (!file) return;
  try {
    await audio.loadFile(file);
    $('track-name').textContent = file.name;
    $('play-pause').disabled = false;
    await player.play();
    $('play-pause').textContent = 'Ⅱ';
  } catch (err) {
    $('audio-note').textContent = `Audio error: ${err.message}`;
  }
});
$('play-pause').onclick = async () => {
  if (player.paused) {
    try { await audio.init(); await player.play(); } catch (e) { $('audio-note').textContent = e.message; }
  } else player.pause();
};
player.addEventListener('play', () => $('play-pause').textContent = 'Ⅱ');
player.addEventListener('pause', () => $('play-pause').textContent = '▶');
player.addEventListener('timeupdate', () => {
  $('time-current').textContent = formatTime(player.currentTime);
  if (Number.isFinite(player.duration) && player.duration > 0) {
    $('progress').value = String(Math.round(1000 * player.currentTime / player.duration));
  }
});
player.addEventListener('loadedmetadata', () => $('time-total').textContent = formatTime(player.duration));
$('progress').addEventListener('input', () => {
  if (Number.isFinite(player.duration)) player.currentTime = player.duration * Number($('progress').value) / 1000;
});

// Live capture can only start from an explicit user gesture and permission grant.
$('mic-btn').onclick = async () => {
  if (audio.mode === 'microphone') { audio.stopStream(); $('mic-btn').classList.remove('active'); return; }
  try { await audio.startMicrophone(); $('mic-btn').classList.add('active'); $('share-btn').classList.remove('active'); }
  catch(e) { $('audio-note').textContent = `Microphone: ${e.message}`; }
};
$('share-btn').onclick = async () => {
  if (audio.mode === 'screen audio') { audio.stopStream(); $('share-btn').classList.remove('active'); return; }
  try { await audio.startDisplayAudio(); $('share-btn').classList.add('active'); $('mic-btn').classList.remove('active'); }
  catch(e) { $('audio-note').textContent = `Capture: ${e.message}`; }
};

const toggleFull = async () => {
  if (document.fullscreenElement) await document.exitFullscreen();
  else await $('screen').requestFullscreen();
};
$('fullscreen').onclick = toggleFull;
window.addEventListener('keydown', e => {
  if (e.target?.matches('input')) return;
  if (e.key.toLowerCase() === 'f') toggleFull();
  if (e.key === 'ArrowRight') switchScene(SCENES[(current.id + 1) % SCENES.length]);
  if (e.key === 'ArrowLeft') switchScene(SCENES[(current.id + SCENES.length - 1) % SCENES.length]);
});

function frame(now) {
  requestAnimationFrame(frame);
  const seconds = (now - timeStart) / 1000;
  let bands = audio.update();
  if ($('demo').checked && audio.mode === 'none') {
    // Optional synthetic amplitude envelope: useful without an audio file.
    bands = [0.25 + Math.pow(Math.max(0,Math.sin(seconds * 4.5)),7)*0.65,
             0.28 + Math.sin(seconds*1.1)*0.13, 0.18 + Math.cos(seconds*2.5)*0.1];
  }
  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.useProgram(program);
  gl.bindVertexArray(vao);
  gl.uniform2f(loc.u_resolution, canvas.width, canvas.height);
  gl.uniform1f(loc.u_time, seconds);
  gl.uniform3f(loc.u_audio, bands[0], bands[1], bands[2]);
  gl.uniform1f(loc.u_reactivity, getSlider('reactive',0.01));
  gl.uniform1f(loc.u_intensity, getSlider('intensity',0.01));
  gl.uniform1f(loc.u_hue, getSlider('hue',Math.PI/180));
  gl.uniform1f(loc.u_authentic, $('authentic').checked ? 1 : 0);
  gl.uniform1i(loc.u_mode, current.id);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  frameSum += Math.min(200, now-lastFrame);
  frameCounter++;
  if(frameSum > 900) {
    $('fps').textContent = `${Math.round(1000*frameCounter/frameSum)} FPS`;
    frameSum=0; frameCounter=0;
  }
  lastFrame=now;
}
requestAnimationFrame(frame);
window.addEventListener('beforeunload', () => audio.dispose());

// Exposes harmless verification state to automated browser smoke tests.
window.visualLabDebug = { scenes: SCENES.map(s=>({id:s.id,name:s.name,system:s.system})), get activeScene() { return current.id; } };
