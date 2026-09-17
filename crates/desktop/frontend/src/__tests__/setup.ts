import '@testing-library/jest-dom/vitest';

// Polyfill navigator.clipboard
Object.assign(navigator, {
  clipboard: {
    writeText: async () => Promise.resolve(),
    readText: async () => Promise.resolve(''),
  },
});

// Polyfill HTMLAudioElement
class MockAudio {
  src: string;
  onended: (() => void) | null = null;
  onerror: (() => void) | null = null;
  constructor(src = '') {
    this.src = src;
  }
  play() {
    return Promise.resolve();
  }
  pause() {}
}

(window as unknown as { Audio: typeof MockAudio }).Audio = MockAudio;
