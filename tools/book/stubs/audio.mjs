// A sound machine that makes no sound: every method exists and does nothing.
const quiet = new Proxy(function () {}, { get: (_t, k) => (k === 'then' ? undefined : quiet), apply: () => quiet, set: () => true, construct: () => quiet });
export class RetroAudio { constructor() { return quiet; } }
