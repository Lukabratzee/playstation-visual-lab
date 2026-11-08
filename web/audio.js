import { averageBand, smooth } from './analysis.js';
/**
 * Audio capture / analysis driver, deliberately separate from rendering.
 *  - File playback is passed unaltered to the default speakers.
 *  - Mic and display streams are analysed only (no speaker feedback).
 *  - Browser display/system audio capture varies by OS and browser.
 * Production native engine will implement macOS ScreenCaptureKit / Windows
 * WASAPI loopback / Linux PipeWire as separate adapters instead.
 */
export class AudioEngine {
  constructor(player, onStatus) {
    this.player = player;
    this.onStatus = onStatus;
    this.ctx = null;
    this.analyser = null;
    this.fileNode = null;
    this.streamNode = null;
    this.stream = null;
    this.url = null;
    this.bands = [0, 0, 0];
    this.mode = 'none';
  }

  async init() {
    if (this.ctx) {
      await this.ctx.resume();
      return;
    }
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) throw new Error('This browser does not support Web Audio.');
    this.ctx = new Ctx();
    this.analyser = this.ctx.createAnalyser();
    this.analyser.fftSize = 2048;
    this.analyser.smoothingTimeConstant = 0.76;
    this.frequency = new Uint8Array(this.analyser.frequencyBinCount);
    // CreateMediaElementSource may only be called once per HTMLMediaElement.
    this.fileNode = this.ctx.createMediaElementSource(this.player);
    this.fileNode.connect(this.analyser);
    this.analyser.connect(this.ctx.destination);
  }

  async loadFile(file) {
    await this.init();
    this.stopStream();
    this.player.pause();
    if (this.url) URL.revokeObjectURL(this.url);
    this.url = URL.createObjectURL(file);
    this.player.src = this.url;
    this.player.load();
    this.mode = 'file';
    this.onStatus(`Loaded: ${file.name}`);
  }

  async startMicrophone() {
    await this.init();
    if (!navigator.mediaDevices?.getUserMedia) throw new Error('Microphone capture is unavailable.');
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true, video: false });
    this.connectStream(stream, 'microphone');
    this.onStatus('Microphone input · not passed to speakers');
  }

  async startDisplayAudio() {
    await this.init();
    if (!navigator.mediaDevices?.getDisplayMedia) throw new Error('Screen/audio capture is unsupported by this browser.');
    // Requesting a display is required by the browser capture API. Audio is
    // optional and must be checked; this does not silently capture the desktop.
    const stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: true });
    if (stream.getAudioTracks().length === 0) {
      stream.getTracks().forEach(track => track.stop());
      throw new Error('No audio track was shared. Try Chrome tab audio, or use a music file.');
    }
    this.connectStream(stream, 'screen audio');
    this.onStatus('Shared tab/screen audio · analysed only');
  }

  connectStream(stream, label) {
    this.stopStream();
    this.player.pause();
    this.stream = stream;
    this.streamNode = this.ctx.createMediaStreamSource(stream);
    // Connect to analyser but not destination. Existing source audio is
    // heard via its own originating application, not re-amplified here.
    this.streamNode.connect(this.analyser);
    this.mode = label;
    stream.getTracks().forEach(track => track.addEventListener('ended', () => {
      if (this.stream === stream) this.stopStream();
    }));
  }

  stopStream() {
    if (this.streamNode) this.streamNode.disconnect();
    if (this.stream) this.stream.getTracks().forEach(t => t.stop());
    this.stream = null;
    this.streamNode = null;
    if (this.mode === 'microphone' || this.mode === 'screen audio') {
      this.mode = 'none';
      this.onStatus('Live input stopped');
    }
  }

  update() {
    if (!this.analyser || !this.ctx || this.ctx.state !== 'running') return this.bands;
    this.analyser.getByteFrequencyData(this.frequency);
    const bands = [[30, 180], [180, 2200], [2200, 12000]];
    for (let i = 0; i < 3; i++) {
      const [min, max] = bands[i];
      const raw = averageBand(this.frequency, this.ctx.sampleRate, this.analyser.fftSize, min, max);
      // Gently boost lower volumes without hard clipping all samples.
      const scaled = Math.min(1, Math.pow(raw * 1.6, 0.85));
      this.bands[i] = smooth(this.bands[i], scaled);
    }
    return this.bands;
  }

  dispose() {
    this.stopStream();
    this.player.pause();
    if (this.url) URL.revokeObjectURL(this.url);
    this.ctx?.close();
  }
}
