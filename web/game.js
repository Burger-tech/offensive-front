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
  let replay;
  Object.assign(importObject.env, {
    replay_open() {
      const picker = document.createElement('input');
      picker.type = 'file';
      picker.accept = '.ofr';
      picker.onchange = async () => {
        const file = picker.files[0];
        if (!file) return;
        try {
          if (!file.size || file.size > 8_000_000) throw new Error();
          replay = new Uint8Array(await file.arrayBuffer());
        } catch { replay = new Uint8Array([0]); }
        canvas.focus();
      };
      picker.click();
    },
    replay_read(ptr) {
      if (!ptr) return replay?.length ?? 0;
      new Uint8Array(wasm_memory.buffer, ptr, replay.length).set(replay);
      replay = undefined;
      return 0;
    },
    replay_save(ptr, length) {
      const a = document.createElement('a');
      const blob = new Blob([new Uint8Array(wasm_memory.buffer, ptr, length)]);
      a.href = URL.createObjectURL(blob);
      a.download = `match-${Date.now()}.ofr`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 30000);
    },
    front_random(ptr, len) {
      crypto.getRandomValues(new Uint8Array(wasm_memory.buffer, ptr, len));
    },
    front_settings(value) {
      try {
        if (value >= 0) localStorage.setItem('front.audio', value);
        return Number(localStorage.getItem('front.audio') ?? 3);
      } catch { return 3; }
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
