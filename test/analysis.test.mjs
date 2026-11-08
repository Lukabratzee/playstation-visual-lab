import test from 'node:test';
import assert from 'node:assert/strict';
import { averageBand, smooth, formatTime } from '../web/analysis.js';

test('band averaging samples only the requested frequency interval', () => {
  const bins = Uint8Array.from([0,255,255,0,0,0,0,0]);
  // 800 Hz samplerate / 8 FFT => 100 Hz bins; 100..200 covers bins 1..2.
  assert.equal(averageBand(bins, 800, 8, 100, 200), 1);
});
test('band averaging tolerates out-of-bounds range and empty data', () => {
  assert.equal(averageBand(new Uint8Array(0), 48000, 2048, 30, 200), 0);
  assert.equal(averageBand(Uint8Array.of(255), 48000, 2048, 30000, 40000), 0);
});
test('smoothing rises quickly and decays slowly', () => {
  assert.ok(smooth(0,1) > smooth(1,0)*0.2);
  assert.equal(smooth(0,1,0.5),0.5);
});
test('timestamps are formatted as m:ss', () => {
  assert.equal(formatTime(72.9),'1:12');
  assert.equal(formatTime(Number.NaN),'0:00');
});
