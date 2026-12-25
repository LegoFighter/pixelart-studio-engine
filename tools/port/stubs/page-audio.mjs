// The page's audio without a sound device: a context that is always running and makes no sound. The games' own
// synthesizer (pixel-core's RetroAudio) plays into it as into a browser's; what it was asked to play is noted one
// level higher, where its numbers are still whole (stubs/shell.mjs).
const param = () => ({ value: 0, setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {} });
const node = (more) => Object.assign({ connect(to) { return to; }, disconnect() {}, start() {}, stop() {} }, more);

const context = {
  state: 'running',
  currentTime: 0,
  sampleRate: 44100,
  destination: node({}),
  resume: async () => {},
  createGain: () => node({ gain: param() }),
  createBiquadFilter: () => node({ type: 'lowpass', frequency: param(), Q: param() }),
  createBuffer: (_channels, length, rate) => ({ length, sampleRate: rate, getChannelData: () => new Float32Array(length) }),
  createOscillator: () => node({ type: 'sine', frequency: param() }),
  createBufferSource: () => node({ buffer: null }),
};

export function audioContext() { return context; }
export function onAudio(then) { then(context); return () => {}; }
export function unlockAudio() { return context; }
