/** Shared, pure audio maths; easy to unit test without the browser. */
export function averageBand(bins, sampleRate, fftSize, minHz, maxHz) {
  if (!(bins?.length) || sampleRate <= 0 || fftSize <= 0) return 0;
  const binHz = sampleRate / fftSize;
  const first = Math.max(0, Math.floor(minHz / binHz));
  const last = Math.min(bins.length - 1, Math.ceil(maxHz / binHz));
  if (first > last) return 0;
  let sum = 0;
  for (let i = first; i <= last; i++) sum += bins[i] / 255;
  return sum / (last - first + 1);
}
export function smooth(previous, incoming, rise = 0.42, fall = 0.14) {
  const alpha = incoming > previous ? rise : fall;
  return previous + (incoming - previous) * alpha;
}
export function formatTime(seconds) {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00';
  const n = Math.floor(seconds);
  return `${Math.floor(n / 60)}:${String(n % 60).padStart(2, '0')}`;
}
