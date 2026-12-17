(() => {
  const loading = document.querySelector('#loading');
  const fail = () => {
    loading.hidden = false;
    document.querySelector('#status').textContent = 'Cannot start the campaign. Check WebGL and available memory, then reload.';
  };
  addEventListener('error', fail);
  canvas.addEventListener('webglcontextlost', fail);
  canvas.addEventListener('contextmenu', e => e.preventDefault());
  let audio, next = 0, ready = false;
  function unlock() {
    if (!ready || !window.AudioContext) return;
    if (!audio) {
      audio = new AudioContext();
      setInterval(fillAudio, 30);
    }
    if (audio.state === 'suspended') audio.resume();
  }
  addEventListener('pointerdown', unlock);
  addEventListener('keydown', unlock);
  function fillAudio() {
    if (audio.state !== 'running' || document.hidden) return;
    // Keep a short queue of the desktop mix, resampled by Web Audio.
    const now = audio.currentTime;
    next = Math.max(next, now);
    while (next < now + 0.14) {
      const ptr = wasm_exports.front_audio();
      const pcm = new Int16Array(wasm_memory.buffer, ptr, 4096);
      const buffer = audio.createBuffer(2, 2048, 44100);
      for (let c = 0; c < 2; c++) {
        const samples = buffer.getChannelData(c);
        for (let i = 0; i < samples.length; i++) samples[i] = pcm[2*i+c] / 32768;
      }
      const source = audio.createBufferSource();
      source.buffer = buffer;
      source.connect(audio.destination);
      source.start(next);
      next += buffer.duration;
    }
  }
  Object.assign(importObject.env, {
    front_random(ptr, len) {
      crypto.getRandomValues(new Uint8Array(wasm_memory.buffer, ptr, len));
    },
    front_settings_load(ptr, capacity) {
      try {
        let text = localStorage.getItem('front.settings');
        if (text === null) {
          // Older browser builds stored just the two audio flags.
          const bits = Number(localStorage.getItem('front.audio') ?? 3);
          text = `music=${bits & 1 ? 'on' : 'off'}\neffects=${bits & 2 ? 'on' : 'off'}\n`;
        }
        const bytes = new TextEncoder().encode(text);
        if (bytes.length <= capacity) new Uint8Array(wasm_memory.buffer, ptr, capacity).set(bytes);
        return bytes.length;
      } catch { return 0; }
    },
    front_settings_save(ptr, len) {
      try {
        const bytes = new Uint8Array(wasm_memory.buffer, ptr, len);
        localStorage.setItem('front.settings', new TextDecoder().decode(bytes));
      } catch { /* Storage may be blocked or full. */ }
    },
    front_frame(steps, eras, welcome) {
      if (!ready) { ready = true; loading.hidden = true; canvas.focus(); }
      canvas.dataset.eras = eras;
      canvas.dataset.phase = welcome ? 'welcome' : eras ? 'eras' : 'campaign';
      canvas.dataset.steps = steps;
    }
  });
  if (!window.WebAssembly || !canvas.getContext('webgl', { alpha: false, antialias: new URLSearchParams(location.search).has('msaa') })) return fail();
  // The bundled loader logs but swallows fetch and instantiation errors.
  setTimeout(() => { if (!ready) fail(); }, 60000);
  load('game.wasm');
})();
