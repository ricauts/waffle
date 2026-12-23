// Waffle v0.5 — Modern Glass WebView2 UI Controller (Zero External Dependencies)
(() => {
  const send = (cmd, payload = {}) => {
    if (window.ipc) window.ipc.postMessage(JSON.stringify({ cmd, payload }));
  };

  let S = null;
  let ui = {
    view: 'meetings', // ask | meetings | calendar | memory | settings | benchmarks
    tab: 'document',  // document | ai | raw | telemetry
    settingsTab: 'speech', // speech | ai | audio
    search: '',
    rawTimestamps: true,
    showKeys: false,
    updateLater: '',  // version whose notice was closed; it comes back when Waffle reopens
    calMode: 'workweek', // workweek | week | month
    calAnchor: new Date(),
    calRangeOn: false,
    calStart: '',
    calEnd: '',
    editSummary: false,
    redo: null,       // meeting whose "transcribe again" choices are open
    redoLanguage: '',
    calSetup: false, // calendar feed / filter panel open
    askInput: '',
    askMeetings: [],  // meetings attached to the question; none means all
    askPick: false,   // list for attaching meetings is open
    askFind: '',
    aiFind: '',
    memSearch: '',
    mem: null,        // { version, topics }, only while the Memory page is open
    memAsked: 0,      // version of the memory last asked for
    memOpen: '',      // topic whose entries are shown
    memNew: null,     // { kind, subject, content } being added
    memEdit: null,    // { id, text } being corrected
    memName: null,    // { from, to } topic being renamed
    memShut: { done: true }, // sections that are closed
    memMore: {},      // extra rows shown per section
    memAsk: '',
    guide: false,     // setup reopened from Settings
    obStep: 0,        // index into OB_STEPS
    obStt: 'offline', // offline | cloud
    obModel: '',      // plugin id of the chosen speech model, or '' and 'accurate' for the recommended ones
    obAdvanced: false,
    otherApp: false,  // the setup text for other AI apps is open
    allLanguages: false, // every spoken language listed, not only the common ones
    openModel: '',    // speech model whose details are shown
    hubOpen: false,
    hubQuery: '',
    hubNewest: false,
    hubRepo: '',      // Hugging Face model whose versions are shown
    obCloud: 'Groq',
    aiOpen: null,     // group open in the AI setup, null for the one in use
    aiKey: '',        // API key service on screen, '' for the one in use
    aiLocal: '',      // app of this computer on screen, '' for the one in use
  };

  // Rolling 28-bar waveform state (updated at 20Hz by Rust audio engine)
  const BARS = 28;
  const micWave = new Array(BARS).fill(0);
  const sysWave = new Array(BARS).fill(0);
  let liveElapsedMs = 0;

  // Single-path Bouncy Wave W logo (adapts seamlessly to active Sunset Apricot palette)
  const WAFFLE_LOGO = (sz = 22, live = false) => `<svg${live ? ' class="waffle-logo-live"' : ''} viewBox="0 0 120 120" width="${sz}" height="${sz}" style="flex-shrink:0"><g transform="rotate(-6 60 60)"><path d="M 19 45 C 8 49, 8 73, 19 88 C 29 101, 45 104, 55 95 C 57 93, 58.6 90, 59.6 87.2 C 59.8 78, 58.5 67, 54.8 57.5 C 54.4 56.5, 55.2 56.2, 55.7 57.2 C 59.9 66.2, 61.5 76.8, 61.4 86.2 C 64.5 95.8, 74 102, 86 98.5 C 101 94, 110 74, 111 50 C 112 30, 102 17, 89 19 C 78 21, 73.2 33, 72.6 46.8 C 72.5 57.5, 74.2 68.5, 78.8 75.5 C 79.3 76.2, 78.5 76.8, 77.9 76.0 C 72.6 69.2, 70.6 58.2, 70.7 46.8 C 70.1 30, 61.5 17, 49.5 19 C 38 21, 34.4 36.5, 35.4 51.5 C 36.4 63, 35.8 72.5, 32.8 78.2 C 32.3 79.0, 31.6 78.5, 32.0 77.6 C 34.5 71.8, 34.8 62.5, 33.6 51.8 C 30.2 44.5, 24.5 43, 19 45 Z" fill="var(--primary)"/></g></svg>`;

  const IC = {
    chat: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 11.5a8.4 8.4 0 0 1-8.5 8.5 8.6 8.6 0 0 1-3.9-.9L3 21l1.9-5.6a8.4 8.4 0 0 1-.9-3.9A8.4 8.4 0 0 1 12.5 3 8.4 8.4 0 0 1 21 11.5z"/></svg>`,
    up: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="19" x2="12" y2="5"/><polyline points="6 11 12 5 18 11"/></svg>`,
    doc: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/></svg>`,
    cal: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="18" rx="2"/><line x1="16" y1="2" x2="16" y2="6"/><line x1="8" y1="2" x2="8" y2="6"/><line x1="3" y1="10" x2="21" y2="10"/></svg>`,
    brain: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5a3 3 0 1 0-5.997.125 4 4 0 0 0-2.526 5.77 4 4 0 0 0 .556 6.588A4 4 0 1 0 12 18Z"/><path d="M12 5a3 3 0 1 1 5.997.125 4 4 0 0 1 2.526 5.77 4 4 0 0 1-.556 6.588A4 4 0 1 1 12 18Z"/></svg>`,
    plug: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/></svg>`,
    sliders: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/></svg>`,
    search: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>`,
    sun: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>`,
    moon: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>`,
    popout: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><rect x="3" y="3" width="18" height="18" rx="3"/><rect x="11" y="12" width="7" height="6" rx="1.5" fill="currentColor"/></svg>`,
    expand: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/></svg>`,
    minus: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="5" y1="12" x2="19" y2="12"/></svg>`,
    close: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>`,
    left: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>`,
    right: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 18 15 12 9 6"/></svg>`,
    down: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>`,
    plus: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>`,
    pause: `<svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/></svg>`,
    play: `<svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>`,
    folder: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>`,
    upload: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>`,
    edit: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>`,
    trash: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/></svg>`,
    refresh: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>`,
  };

  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const fmtTime = (ms) => {
    const s = Math.floor((ms || 0) / 1000);
    const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60;
    const p = (n) => String(n).padStart(2, '0');
    return h > 0 ? `${p(h)}:${p(m)}:${p(sec)}` : `${p(m)}:${p(sec)}`;
  };
  const hhmm = (d) => d.toTimeString().slice(0, 5);
  const isLive = (m) => S.is_recording && S.recording_meeting_id === m.id;
  const meetingEnd = (m) => isLive(m) ? new Date()
    : m.ended_at ? new Date(m.ended_at)
    : new Date(new Date(m.created_at).getTime() + (m.duration_ms || 0));
  const fmtDur = (ms) => {
    const min = Math.round((ms || 0) / 60000);
    if (min < 1) return `${Math.round((ms || 0) / 1000)} s`;
    return min < 60 ? `${min} min` : `${Math.floor(min / 60)} h${min % 60 ? ` ${min % 60} min` : ''}`;
  };
  // A JS value that is safe inside a double-quoted inline handler.
  const arg = (v) => esc(JSON.stringify(v));
  const dayLabel = (iso) => {
    const d = new Date(iso), now = new Date();
    const yest = new Date(now); yest.setDate(now.getDate() - 1);
    if (ymd(d) === ymd(now)) return 'Today';
    if (ymd(d) === ymd(yest)) return 'Yesterday';
    return d.toLocaleDateString(locale(), { weekday: 'short', month: 'short', day: 'numeric' });
  };
  const ymd = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  const startOfWeek = (d) => {
    const c = new Date(d.getFullYear(), d.getMonth(), d.getDate());
    const day = (c.getDay() + 6) % 7; // Mon=0
    c.setDate(c.getDate() - day);
    return c;
  };

  const uiLang = () => S?.config.ui_language || 'en';
  const t = (text) => Translate.text(text, uiLang());
  // Keeps the region's own date order when Windows is set to the same language.
  const locale = () => (navigator.language.startsWith(uiLang()) ? navigator.language : uiLang());

  const toast = (msg) => {
    const el = document.getElementById('toast');
    if (!el) return;
    el.textContent = t(msg);
    el.classList.remove('hidden');
    clearTimeout(toast._t);
    toast._t = setTimeout(() => el.classList.add('hidden'), 2400);
  };

  const speakerColor = (sid) => {
    if (sid === 'you') return 'var(--speaker-you)';
    // People in the room start two colours further on, so the first of them differs from the first in the call.
    const [, where, n] = /^(speaker|room)_(\d+)$/.exec(sid) || [];
    let h = 0; for (let i = 0; i < sid.length; i++) h = (h * 31 + sid.charCodeAt(i)) >>> 0;
    return `var(--speaker-${((n ? Number(n) + (where === 'room' ? 1 : -1) : h) % 7) + 1})`;
  };

  // Names Waffle gave ("Person 2") are shown in the app's language; names people typed stay as they are.
  const speakerName = (m, sid) => {
    const name = m.speakers?.[sid] || sid;
    return /^(Person|Speaker) \d+$/.test(name) || sid === 'pending' ? t(name) : name;
  };

  // With voice memory on: ask who a voice sounds like, or offer to remember the voice of someone named.
  const voiceAction = (m, sid, name) => {
    if (!S.config.voice_memory || !plugin('voiceprint-model').installed) return '';
    const known = S.known_voices.find((p) => p.id === m.voice_guesses?.[sid]);
    if (known) return `<div class="voice-ask"><span>Is this <b translate="no">${esc(known.name)}</b>?</span>
      <button class="btn btn-sm" onclick="W.answerVoice(${arg(sid)},true)">Yes</button><button class="btn btn-sm btn-quiet" onclick="W.answerVoice(${arg(sid)},false)">No</button></div>`;
    const unnamed = /^(Person|Speaker) \d+$/.test(m.speakers?.[sid] || sid);
    const learned = S.known_voices.some((p) => p.name.toLowerCase() === name.toLowerCase());
    return unnamed || learned || !m.audio_file ? '' : `<button class="link voice-keep" title="Waffle will suggest this name in later meetings. Ask the person first" onclick="W.rememberVoice(${arg(sid)})">Remember voice</button>`;
  };

  // "Claude Sonnet (newest)" and the like have a phrase in them; versions and file names do not change.
  const aiModel = () => t(S.ai_model_name);

  const getActiveMeeting = () => (S?.meetings || []).find((m) => m.id === S.selected_meeting_id) || S?.meetings?.[0] || null;

  // Waveform Canvas Painter (runs smoothly without full DOM re-render!)
  const drawWave = () => {
    const canvas = document.getElementById('waveCanvas');
    if (!canvas || !S) return;
    const dpr = window.devicePixelRatio || 1;
    const rect = canvas.getBoundingClientRect();
    if (rect.width < 10) return;
    if (canvas.width !== Math.round(rect.width * dpr)) {
      canvas.width = Math.round(rect.width * dpr);
      canvas.height = Math.round(rect.height * dpr);
    }
    const ctx = canvas.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, rect.width, rect.height);

    const cs = getComputedStyle(canvas);
    const colBase = cs.getPropertyValue('--base-2').trim() || '#E09F3E';
    const colContrast = cs.getPropertyValue('--matcha').trim() || '#46A88C';
    const colIdle = cs.getPropertyValue('--border-strong').trim() || 'rgba(128,128,128,0.28)';

    const bars = S.window_mode === 'mini' ? Math.max(5, Math.min(10, Math.floor(rect.width / 5.5))) : BARS;
    const offset = BARS - bars;
    const gap = S.window_mode === 'mini' ? 2.5 : 3;
    const bw = Math.max(2, Math.floor(((rect.width - gap * (bars - 1)) / bars) * 2) / 2);
    const totalW = bars * bw + (bars - 1) * gap;
    const startX = (rect.width - totalW) / 2;
    const mid = rect.height / 2;
    const active = S.is_recording && !S.is_paused;

    for (let i = 0; i < bars; i++) {
      const mv = micWave[offset + i] || 0;
      const sv = sysWave[offset + i] || 0;
      const e = Math.max(mv, sv);
      const norm = active ? Math.min(1, Math.max(0.16, e * 10.5)) : 0.16;
      const hh = Math.max(2, norm * (rect.height * 0.44));
      const x = startX + i * (bw + gap);
      ctx.fillStyle = !active || e < 0.003 ? colIdle : (sv > mv * 1.15 ? colContrast : colBase);
      ctx.beginPath();
      ctx.roundRect(x, mid - hh, bw, hh * 2, 99);
      ctx.fill();
    }
  };

  window.__waffleLevels = (mic, sys, _ms, _ss, elapsedMs) => {
    micWave.shift(); micWave.push(mic);
    sysWave.shift(); sysWave.push(sys);
    liveElapsedMs = elapsedMs;
    const timer = document.getElementById('liveTimer');
    if (timer) timer.textContent = fmtTime(elapsedMs);
    drawWave();
  };

  // The recorder bar is clear, so its text turns dark over bright pages and light over dark ones.
  // The gap between the two limits stops it flickering over mid tones.
  window.__waffleBackdrop = (level) => {
    const now = document.documentElement.dataset.backdrop;
    const next = level > 150 ? 'light' : level < 115 ? 'dark' : now || 'dark';
    if (next !== now) { document.documentElement.dataset.backdrop = next; drawWave(); }
  };
  setInterval(() => { if (S?.window_mode === 'mini') send('sense_backdrop'); }, 1200);

  window.__waffleStats = (_pct, _cost) => {
    // Non-destructive telemetry hook (never tears down DOM during recording)
  };

  window.__waffleStatus = (msg) => {
    if (S) S.status_line = msg;
    const el = document.getElementById('titlebarStatus');
    if (el) el.textContent = t(msg);
  };

  window.__waffleRetranscribeProgress = (mid, pct, processedMs, totalMs, segments) => {
    if (!S) return;
    S.retranscribing_meeting_id = mid;
    S.retranscribe_progress = { meeting_id: mid, pct, processed_ms: processedMs, total_ms: totalMs, segments };
    const sidePct = document.getElementById(`sideProgPct_${mid}`);
    if (sidePct) sidePct.textContent = `${pct}%`;
    const sideFill = document.getElementById(`sideProgFill_${mid}`);
    if (sideFill) sideFill.style.width = `${Math.max(3, Math.min(100, pct))}%`;
    const mainTxt = document.getElementById(`mainProgTxt_${mid}`);
    if (mainTxt) {
      const timeLabel = totalMs > 0 ? ` (${fmtTime(processedMs)} of ${fmtTime(totalMs)})` : '';
      mainTxt.textContent = t(`Transcribing ${pct}%${timeLabel}`);
    }
    const mainFill = document.getElementById(`mainProgFill_${mid}`);
    if (mainFill) mainFill.style.width = `${Math.max(3, Math.min(100, pct))}%`;
  };

  window.__waffleToast = (msg) => toast(msg);

  window.__waffleMemory = (memory) => {
    if (ui.view !== 'memory') return;
    ui.mem = memory;
    if (pressed) pendingState ??= S; else window.__waffleState(S);
  };

  window.__waffleMemoryChanged = (changes) => {
    if (changes) ui.memAsk = '';
    toast(changes ? 'Memory updated.' : 'Nothing to change in memory.');
    render();
  };

  const mb = (bytes) => Math.round((bytes || 0) / 1e6);
  const dlText = (p) => (p.progress_total ? `${mb(p.progress_bytes)} of ${mb(p.progress_total)} MB` : 'Starting…');
  const dlPct = (p) => (p.progress_total ? Math.min(100, (p.progress_bytes / p.progress_total) * 100) : 0);
  const dlBar = (p, name) => `<div data-dl="${p.id}" class="dl">
    <div class="dl-row"><span>${esc(name)}</span><span class="dl-text">${dlText(p)}</span></div>
    <div class="progress-track"><div class="progress-fill" style="width:${dlPct(p)}%"></div></div>
  </div>`;
  // Moves the bars in place, without a render.
  window.__waffleProgress = ([id, bytes, total, stage]) => {
    const p = (S?.plugins || []).find((x) => x.id === id);
    if (!p) return;
    Object.assign(p, { progress_bytes: bytes, progress_total: total, progress_stage: stage });
    document.querySelectorAll(`[data-dl="${id}"]`).forEach((el) => {
      el.querySelector('.dl-text').textContent = t(dlText(p));
      el.querySelector('.progress-fill').style.width = `${dlPct(p)}%`;
    });
  };

  const resolvePalette = (p) => (['apricot', 'persimmon', 'tangerine'].includes(p) ? p : 'apricot');

  // Rendering replaces the buttons, so an update that lands between press and release would lose the click.
  let pressed = false;
  let pendingState = null;
  document.addEventListener('pointerdown', (e) => { pressed = Boolean(e.target.closest('button')); }, true);
  const released = () => setTimeout(() => {
    pressed = false;
    const next = pendingState;
    pendingState = null;
    if (next) window.__waffleState(next);
  });
  ['pointerup', 'pointercancel', 'blur'].forEach((type) => window.addEventListener(type, released, true));

  window.__waffleState = (nextState) => {
    if (pressed) { pendingState = nextState; return; }
    const activeEl = document.activeElement;
    const prevFocus = activeEl?.id;
    const prevSelStart = activeEl?.selectionStart;
    const prevVal = (prevFocus === 'notesBox' || prevFocus === 'meetingTitleInput' || prevFocus === 'aiSumBox' || prevFocus === 'hubQuery' || /^(ob|aiKey|aiUrl)/.test(prevFocus))
      ? activeEl.value : null;
    // Removing a field makes the browser report it as changed, which would save half-typed text.
    if (prevVal !== null) activeEl.onchange = null;
    const connected = S?.connecting && !nextState.connecting && !nextState.connect_error;
    S = nextState;
    if (connected) loadAiModels(true);
    liveElapsedMs = S.elapsed_ms || 0;
    const pal = resolvePalette(S.config.theme_palette);
    document.body.className = `mode-${S.window_mode} theme-${S.config.dark_mode ? 'dark' : 'light'} palette-${pal}`;
    render();
    drawWave();
    if (prevFocus) {
      const el = document.getElementById(prevFocus);
      if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA')) {
        if (prevVal !== null && el.value !== prevVal) {
          el.value = prevVal;
          // The new element was not edited by hand, so the browser will not report this text either.
          let reported = false;
          el.addEventListener('change', () => { reported = true; });
          el.addEventListener('blur', () => { if (!reported) el.dispatchEvent(new Event('change')); }, { once: true });
        }
        el.focus();
        if (typeof prevSelStart === 'number') {
          try { el.setSelectionRange(prevSelStart, prevSelStart); } catch {}
        }
      }
    }
  };

  const patchConfig = (changes) => {
    const updated = { ...S.config, ...changes };
    S.config = updated;
    send('save_config', updated);
  };

  // ================= RECORDER BAR (196×34) =================
  const renderMini = () => {
    const isRec = S.is_recording;
    const isPaused = S.is_paused;

    return `
      <div class="mini-pill" data-drag>
        ${WAFFLE_LOGO(17, isRec && !isPaused)}
        ${isRec ? `
          <span id="liveTimer" class="mini-timer" data-drag>${fmtTime(liveElapsedMs)}</span>
          <canvas id="waveCanvas" class="mini-wave" data-drag></canvas>
          <button class="mini-btn" title="${isPaused ? 'Resume' : 'Pause'}" aria-label="${isPaused ? 'Resume' : 'Pause'}" onclick="W.togglePause()">${isPaused ? IC.play : IC.pause}</button>
          <button class="mini-btn stop" title="Stop and save" aria-label="Stop and save" onclick="W.stopRec()"><span class="stop-square"></span></button>` : `
          <button class="mini-rec" onclick="W.startRec()"><span class="rec-dot"></span>Record</button>
          <span class="mini-space" data-drag></span>`}
        <button class="mini-btn" title="Open Waffle" aria-label="Open Waffle" onclick="W.setMode('dashboard')">${IC.expand}</button>
        <button class="mini-btn" title="Hide to tray" aria-label="Hide to tray" onclick="W.hideTray()">${IC.minus}</button>
      </div>`;
  };

  // ================= DASHBOARD VIEWS =================
  const UI_LANGUAGES = [['en', 'English'], ['es', 'Español'], ['pt', 'Português'], ['fr', 'Français']];
  const COMMON_LANGUAGES = ['en', 'es', 'pt', 'fr', 'de', 'it', 'zh', 'ja', 'ko', 'ar', 'hi', 'ru'];
  const languageInText = (code) => new Intl.DisplayNames([uiLang()], { type: 'language' }).of(code) || code;
  const languageName = (code) => languageInText(code).replace(/^./, (c) => c.toUpperCase());
  const languageOptions = (autoLabel, current) => {
    const codes = [...new Set([...S.config.spoken_languages, ...COMMON_LANGUAGES, current || 'auto'])].filter((c) => c !== 'auto');
    return `<option value="auto">${autoLabel}</option>${codes.map((id) => `<option value="${esc(id)}" ${current === id ? 'selected' : ''}>${esc(languageName(id))}</option>`).join('')}`;
  };
  const languageSelect = () => `<select class="select" aria-label="Language" onchange="W.patchCfg({language:this.value})">${languageOptions('Detect language', S.config.language)}</select>`;
  // Deepgram is told the language when it connects, so it cannot change during a recording.
  const liveLanguageSelect = () => (S.config.provider === 'Deepgram' ? '' : `<select class="select" aria-label="Language of this meeting" title="Language of this meeting" onchange="W.setLiveLanguage(this.value)">${languageOptions('Detect language', S.recording_language)}</select>`);
  const retranscribeBox = () => `<div class="card redo">
    <label><span class="field-label">Language of this meeting</span>
      <select id="redoLanguage" class="select" onchange="W.setRedoLanguage(this.value)">${languageOptions('Detect language', ui.redoLanguage || S.config.language)}</select></label>
    <div><span class="field-label">Speech model</span><span class="redo-model"><span translate="no">${esc(speechName())}</span> <button class="link" onclick="W.openSettingsTab('speech')">Change model</button></span></div>
    <div class="row-gap"><button class="btn" onclick="W.toggleRedo()">Cancel</button><button class="btn btn-primary" onclick="W.retranscribe()">Transcribe again</button></div>
    <small>The names you gave to people are kept. The current text is replaced only when the new one is complete.</small>
    ${S.config.provider === 'LocalWhisper' && S.config.model.endsWith('.bin') ? '<small>Whisper keeps to one language for the whole recording. If this meeting mixes languages, choose Cohere Transcribe 2 Nano.</small>' : ''}
  </div>`;
  const aiLanguageSelect = () => `<select class="select" style="width:180px" aria-label="Language of names and summaries" onchange="W.patchCfg({ai_language:this.value})">${languageOptions('Same as transcript', S.config.ai_language)}</select>`;
  const sourceSelect = () => `<select class="select" aria-label="What to record" onchange="W.setCaptureMode(this.value)">
    ${[['MicAndSystem', 'Microphone and speakers'], ['MicOnly', 'Microphone only'], ['SystemOnly', 'Speakers only']]
      .map(([id, label]) => `<option value="${id}" ${S.config.capture_mode === id ? 'selected' : ''}>${label}</option>`).join('')}
  </select>`;
  const switchLabel = (label, on, onclick) =>
    `<button class="switch-label" role="switch" aria-checked="${on}" onclick="${onclick}">${label}<span class="switch ${on ? 'on' : ''}"></span></button>`;

  const renderMeetingView = () => {
    const m = getActiveMeeting();
    if (!m) return `<div class="empty"><h3>No meetings yet</h3><p>Press Record to capture a call or an in-person conversation.</p></div>`;
    const bwSaved = m.stats.raw_capture_bytes > 0 ? ((1 - m.stats.compressed_upload_bytes / m.stats.raw_capture_bytes) * 100).toFixed(1) : null;
    const heard = new Set((m.segments || []).map((seg) => seg.speaker_id));
    const speakers = Object.entries(m.speakers || {}).filter(([sid]) => heard.has(sid) && sid !== 'pending').map(([sid]) => [sid, speakerName(m, sid)]);

    let bodyHtml = '';
    const isRetranscribingThis = S.retranscribing_meeting_id === m.id;
    const rtProg = isRetranscribingThis ? S.retranscribe_progress : null;
    const retDays = S.config.wav_retention_days ?? 7;
    const retLabel = retDays === 0 ? 'Audio saved' : `Audio kept ${retDays} days`;

    if (ui.tab === 'document') {
      // Coalesce consecutive turns by speaker
      const turns = [];
      for (const seg of m.segments || []) {
        const name = speakerName(m, seg.speaker_id);
        const prev = turns[turns.length - 1];
        if (prev && prev.speaker_id === seg.speaker_id && seg.start_ms - prev.end_ms <= 20000) {
          prev.text += ' ' + seg.text;
          prev.end_ms = seg.end_ms;
        } else {
          turns.push({ ...seg, name });
        }
      }
      const interimHtml = (isLive(m) ? Object.values(S.interim || {}) : []).map(([sid, txt]) =>
        `<div class="turn turn-live"><span class="turn-time">now</span><div><span class="turn-speaker" style="color:${speakerColor(sid)}">${esc(speakerName(m, sid))}</span><div class="turn-text">${esc(txt)}</div></div></div>`
      ).join('');

      const progressBannerHtml = isRetranscribingThis ? (() => {
        const pct = Math.max(2, Math.min(100, Math.round(rtProg?.pct || 2)));
        const tStr = rtProg?.total_ms > 0 ? ` (${fmtTime(rtProg.processed_ms || 0)} of ${fmtTime(rtProg.total_ms)})` : '';
        return `
          <div class="retranscribe-banner">
            <div class="retranscribe-top">
              <div style="display:flex;align-items:center;gap:8px;min-width:0">
                <span class="pulse-dot" style="background:var(--primary)"></span>
                <span id="mainProgTxt_${m.id}" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">Transcribing ${pct}%${tStr}</span>
              </div>
              <button class="btn btn-sm" onclick="W.cancelRetranscribe()">Stop</button>
            </div>
            <div class="retranscribe-track"><div id="mainProgFill_${m.id}" class="retranscribe-fill" style="width:${pct}%"></div></div>
          </div>`;
      })() : '';

      const emptyTranscriptHtml = (() => {
        if (isRetranscribingThis) {
          return `<p class="empty">You can keep using Waffle while this runs.</p>`;
        }
        if (isLive(m)) return `<p class="empty">Listening. Words appear here as people speak.</p>`;
        if (m.audio_file) {
          return `
            <div class="empty">
              <h3>No transcript yet</h3>
              <p>The audio is saved (${fmtDur(m.duration_ms)}). Transcribe it with ${esc(speechName())}, or pick another model first.</p>
              <div class="row-gap">
                ${languageSelect()}
                <button class="btn btn-primary" onclick="W.retranscribe()">Transcribe audio</button>
                <button class="btn" onclick="W.openSettingsTab('speech')">Change model</button>
              </div>
            </div>`;
        }
        const c = S.config;
        const hasCloudKey = Boolean((c.groq_api_key || '').trim() || (c.deepgram_api_key || '').trim() || (c.openai_api_key || '').trim());
        const sttReady = (c.provider === 'LocalWhisper' && speechReady(activeSpeech())) || (c.provider !== 'LocalWhisper' && (hasCloudKey || c.provider === 'DemoLocal' || (c.provider === 'CustomOpenAI' && c.custom_endpoint_url)));
        const activeDls = (S.plugins || []).filter((p) => p.progress_stage != null);
        return `
          <div class="empty">
            <h3>${activeDls.length ? 'Getting transcription ready' : sttReady ? 'Ready to record' : 'Set up transcription first'}</h3>
            <p>Waffle listens to this computer directly. No bot joins the call.</p>
            ${activeDls.length ? `<div class="dl-list">
              ${activeDls.map((p) => dlBar(p, dlName(p))).join('')}
            </div>` : !sttReady ? `<div class="row-gap">
              <button class="btn btn-primary" onclick="W.setupSpeech()">Set up transcription</button>
              <button class="btn" onclick="W.openSetupGuide()">Setup guide</button>
            </div>` : `<div class="row-gap">${sourceSelect()}${languageSelect()}</div>`}
          </div>`;
      })();

      bodyHtml = `
        <div class="doc-split">
          <div class="doc-col-main">
            ${progressBannerHtml}
            ${turns.length === 0 && !interimHtml ? emptyTranscriptHtml : turns.map((t) => `<div class="turn">
              <span class="turn-time">${fmtTime(t.start_ms)}</span>
              <div>
                <span class="turn-speaker" style="color:${speakerColor(t.speaker_id)}">${esc(t.name)}</span>
                <div class="turn-text selectable">${esc(t.text)}</div>
              </div>
            </div>`).join('') + interimHtml}
          </div>
          <aside class="doc-col-side">
            <label class="field-label" for="notesBox">Your notes</label>
            <textarea id="notesBox" class="notes-area" placeholder="Anything worth remembering. Summaries follow your notes." oninput="W.saveNotes(this.value)">${esc(m.notes_markdown || '')}</textarea>
            ${turns.length && speakers.length ? `<div class="field-label">Speakers</div>
            <div class="speaker-list">
              ${speakers.map(([sid, name]) => `<div class="speaker-row"><button class="speaker-btn" title="Rename ${esc(name)}" onclick="W.renameSpeaker(${arg(sid)},${arg(name)})"><span class="speaker-dot" style="background:${speakerColor(sid)}"></span>${esc(name)}</button>${voiceAction(m, sid, name)}</div>`).join('')}
            </div>` : ''}
          </aside>
        </div>`;
    } else if (ui.tab === 'ai') {
      const editing = ui.editSummary || !m.ai_summary;
      bodyHtml = `
        <section class="card">
          <div class="card-head">
            <h3>Summary</h3>
            <div class="row-gap">
              <select class="select" style="width:230px" aria-label="Summary style" onchange="W.setTpl(this.value)">
                ${S.summary_templates.map((t) => `<option value="${t.id}" ${S.config.default_summary_template === t.id ? 'selected' : ''}>${esc(t.label)}</option>`).join('')}
              </select>
              ${aiLanguageSelect()}
              <button class="btn btn-primary" ${S.ai_busy ? 'disabled' : ''} onclick="W.genSummary()">${S.ai_busy ? 'Writing…' : m.ai_summary ? 'Write again' : 'Write summary'}</button>
            </div>
          </div>
          ${editing
            ? `<textarea id="aiSumBox" class="notes-area" aria-label="Summary" placeholder="Turns the transcript and your notes into a summary you can edit." oninput="W.saveSummary(this.value)">${esc(m.ai_summary || '')}</textarea>`
            : `<div class="md selectable">${S.ai_summary_html}</div>`}
          <div class="card-head summary-foot"><small>${m.ai_summary_provider ? `Written by ${esc(m.ai_summary_provider)}.` : `Uses ${esc(aiModel())}.`} <button class="link" onclick="W.openSettingsTab('ai')">Change model</button></small>
          ${m.ai_summary ? `<div class="row-gap">
            <button class="btn btn-sm" onclick="W.toggleEditSummary()">${editing ? 'Done' : 'Edit'}</button>
            <button class="btn btn-sm" onclick="W.copyText(${arg(m.ai_summary)})">Copy</button>
          </div>` : ''}</div>
        </section>

        <button class="btn" style="align-self:flex-start" onclick="W.askAbout('${m.id}')">${IC.chat} Ask about this meeting</button>`;
    } else if (ui.tab === 'raw') {
      const lines = (m.segments || []).map((seg) => {
        const sp = speakerName(m, seg.speaker_id);
        return ui.rawTimestamps ? `[${fmtTime(seg.start_ms)}] ${sp}: ${seg.text}` : `${sp}: ${seg.text}`;
      }).join('\n');
      bodyHtml = `
        <div class="card-head">
          ${switchLabel('Include timestamps', ui.rawTimestamps, 'W.toggleRawTs()')}
          <div class="row-gap">
            <button class="btn btn-sm" onclick="W.copyText(${arg(lines)})">Copy text</button>
            <button class="btn btn-sm" onclick="W.copyText(${arg(JSON.stringify(m, null, 2))})">Copy JSON</button>
          </div>
        </div>
        <textarea readonly class="textarea raw-text selectable" aria-label="Raw transcript">${esc(lines || 'No transcript yet.')}</textarea>`;
    } else {
      const st = m.stats;
      const silPct = (st.speech_ms_sent + st.silence_ms_gated) > 0 ? ((st.silence_ms_gated / (st.speech_ms_sent + st.silence_ms_gated)) * 100).toFixed(1) : '0.0';
      const avgLat = st.latency_samples_ms?.length ? Math.round(st.latency_samples_ms.reduce((a, b) => a + b, 0) / st.latency_samples_ms.length) : 0;
      const stat = (label, value, note) => `<div class="stat"><dt>${label}</dt><dd>${value}</dd><small>${note}</small></div>`;
      bodyHtml = `
        <dl class="stats">
          ${stat('Transcribed with', esc(m.provider_used), esc(m.model_used))}
          ${stat('Upload saved', `${bwSaved || '0.0'}%`, `${(st.compressed_upload_bytes / 1024).toFixed(1)} KB sent`)}
          ${stat('Silence skipped', `${silPct}%`, `${(st.silence_ms_gated / 1000).toFixed(1)} s not transcribed`)}
          ${stat('Estimated cost', `$${st.estimated_cost_usd.toFixed(4)}`, `$${st.naive_unoptimized_cost_usd.toFixed(4)} without savings`)}
          ${stat('Average delay', `${avgLat} ms`, `${st.echo_duplicates_dropped || 0} echoes removed`)}
        </dl>`;
    }

    const tab = (id, label) => `<button role="tab" aria-selected="${ui.tab === id}" class="tab ${ui.tab === id ? 'active' : ''}" onclick="W.setTab('${id}')">${label}</button>`;
    return `
      <header class="meeting-header">
        <div style="flex:1;min-width:0">
          <input id="meetingTitleInput" class="meeting-title-input" aria-label="Meeting title" value="${esc(m.title)}" oninput="W.saveTitle(this.value)" />
          <div class="meeting-meta">
            <span>${dayLabel(m.created_at)}</span>
            <span>${hhmm(new Date(m.created_at))}${isLive(m) ? `–${t('now')}` : m.duration_ms ? `–${hhmm(meetingEnd(m))}` : ''}</span>
            ${m.duration_ms && !isLive(m) ? `<span>${fmtDur(m.duration_ms)}</span>` : ''}
            ${m.audio_file && !isLive(m) ? `<span title="Set how long audio is kept in Settings">${retLabel}</span>` : ''}
          </div>
        </div>
        ${isLive(m) ? `<div class="live-bar">
          <span id="liveTimer" class="live-timer">${fmtTime(liveElapsedMs)}</span>
          <canvas id="waveCanvas" class="live-wave"></canvas>
          ${S.is_paused ? '<span>Paused</span>' : ''}
          ${liveLanguageSelect()}
        </div>` : ''}
      </header>

      <div class="tab-row">
        <div class="tabs" role="tablist">
          ${tab('document', 'Transcript')}${tab('ai', 'Summary')}${tab('raw', 'Raw text')}${tab('telemetry', 'Details')}
        </div>
        <div class="row-gap">
          ${m.audio_file && m.segments?.length && !isRetranscribingThis && !isLive(m) ? `<button class="btn btn-sm btn-quiet" aria-expanded="${ui.redo === m.id}" onclick="W.toggleRedo()" title="Transcribe the saved audio again">${IC.refresh} Re-transcribe</button>` : ''}
          ${m.segments?.length && !isLive(m) ? `<button class="btn btn-sm btn-quiet" title="Name this meeting from its transcript" onclick="W.nameMeeting()">Name with AI</button>` : ''}
          ${m.segments?.length ? `<button class="btn btn-sm btn-quiet" onclick="W.exportMd()">Copy document</button>` : ''}
          <button class="icon-btn" title="Open meeting folder" aria-label="Open meeting folder" onclick="W.openFolder()">${IC.folder}</button>
        </div>
      </div>

      <div class="workspace-scroll">${ui.redo === m.id && !isRetranscribingThis ? retranscribeBox() : ''}${bodyHtml}</div>`;
  };

  // ================= CALENDAR VIEW (TEAMS STYLE) =================
  // Position a day's events; ones that would cover each other are placed side by side.
  const layoutDay = (events, startH, endH, hourH) => {
    const minH = 17;
    const placed = events.map((x) => {
      const h = Math.max(minH, ((x.to - x.from) / 60) * hourH - 1);
      return { ...x, h, top: Math.min((x.from / 60 - startH) * hourH, (endH - startH) * hourH - h) };
    }).sort((a, b) => a.top - b.top);
    let group = [], groupEnd = -1;
    const closeGroup = () => { const n = Math.max(0, ...group.map((g) => g.lane + 1)); group.forEach((g) => { g.lanes = n; }); };
    placed.forEach((x) => {
      if (x.top >= groupEnd) { closeGroup(); group = []; }
      x.lane = 0;
      while (group.some((g) => g.lane === x.lane && g.top + g.h > x.top)) x.lane++;
      group.push(x);
      groupEnd = Math.max(groupEnd, x.top + x.h);
    });
    closeGroup();
    return placed;
  };

  const calEventHtml = ({ ev, m, st, en, top, h, lane, lanes }) => {
    const time = `${hhmm(st)}–${m && isLive(m) ? t('now') : hhmm(en)}`;
    const title = esc((m || ev).title);
    const pos = `top:${top}px;height:${h}px;left:calc(${(lane / lanes) * 100}% + 2px);right:calc(${(1 - (lane + 1) / lanes) * 100}% + 2px)`;
    const click = m ? `W.openMeeting('${m.id}')` : `W.startScheduled(${S.scheduled_events.indexOf(ev)})`;
    return `<button class="cal-event ${m ? '' : 'ics'} ${h < 32 ? 'compact' : ''}" title="${title}, ${time}" style="${pos}" onclick="${click}">
      <span class="cal-event-title">${title}</span><span class="cal-event-time">${time}</span>
    </button>`;
  };

  let calFirstHour = 8; // where a newly opened week scrolls to
  const renderCalendarView = () => {
    const today = new Date();
    const todayKey = ymd(today);
    const mon = startOfWeek(ui.calAnchor);
    const daysCount = ui.calMode === 'workweek' ? 5 : 7;

    const inRange = (iso) => {
      if (!ui.calRangeOn) return true;
      const k = ymd(new Date(iso));
      if (ui.calStart && k < ui.calStart) return false;
      if (ui.calEnd && k > ui.calEnd) return false;
      return true;
    };

    // Blank notes were never recorded, so they have no time slot.
    const meetings = (S.meetings || []).filter((m) => (m.duration_ms || isLive(m)) && inRange(m.created_at));
    const sched = (S.scheduled_events || []).filter((e) => inRange(e.start));

    let calBody = '';
    if (ui.calMode === 'month') {
      const first = new Date(ui.calAnchor.getFullYear(), ui.calAnchor.getMonth(), 1);
      const gridStart = startOfWeek(first);
      let cells = '';
      for (let i = 0; i < 42; i++) {
        const d = new Date(gridStart); d.setDate(d.getDate() + i);
        const k = ymd(d);
        const inM = d.getMonth() === ui.calAnchor.getMonth();
        const entries = [
          ...meetings.map((m) => ({ at: new Date(m.created_at), title: m.title, cls: '', go: `W.openMeeting('${m.id}')` })),
          ...sched.map((e) => ({ at: new Date(e.start), title: e.title, cls: 'ics', go: `W.startScheduled(${S.scheduled_events.indexOf(e)})` })),
        ].filter((x) => ymd(x.at) === k).sort((a, b) => a.at - b.at);
        cells += `<div class="cal-month-cell ${inM ? '' : 'muted'}">
          <div class="cal-day-num ${k === todayKey ? 'today' : ''}">${d.getDate()}</div>
          ${entries.map((x) => `<button class="cal-month-pill ${x.cls}" title="${esc(x.title)}" onclick="${x.go}"><span>${hhmm(x.at)}</span> ${esc(x.title)}</button>`).join('')}
        </div>`;
      }
      calBody = `<div class="cal-grid-wrap">
        <div class="cal-month-head">${Array.from({ length: 7 }, (_, i) => `<span>${new Date(2024, 0, i + 1).toLocaleDateString(locale(), { weekday: 'short' })}</span>`).join('')}</div>
        <div class="cal-month-grid">${cells}</div>
      </div>`;
    } else {
      const days = [];
      for (let i = 0; i < daysCount; i++) { const d = new Date(mon); d.setDate(d.getDate() + i); days.push(d); }
      const cols = `54px repeat(${daysCount}, 1fr)`;
      const hourH = 48;
      // One entry per event and day it touches, so a meeting that crosses midnight shows on both.
      const all = [
        ...sched.map((ev) => ({ ev, st: new Date(ev.start), en: new Date(ev.end) })),
        ...meetings.map((m) => ({ m, st: new Date(m.created_at), en: meetingEnd(m) })),
      ];
      const byDay = days.map((d) => {
        const next = new Date(d); next.setDate(next.getDate() + 1);
        return all.filter((x) => x.st < next && (x.en > d || x.st >= d)).map((x) => ({
          ...x,
          from: Math.max(0, (x.st - d) / 60000),
          to: Math.min(1440, (x.en - d) / 60000),
        }));
      });
      // Working hours by default, widened so nothing is drawn at the wrong hour.
      const shown = byDay.flat();
      const startH = Math.min(7, ...shown.map((x) => Math.floor(x.from / 60)));
      calFirstHour = Math.min(8, ...byDay.flatMap((evs, i) => evs.filter((x) => x.st >= days[i]).map((x) => x.from / 60)));
      const endH = Math.max(21, ...shown.map((x) => Math.ceil(x.to / 60)));
      const nowMins = today.getHours() * 60 + today.getMinutes();
      const nowTop = ((nowMins - startH * 60) / 60) * hourH;

      calBody = `<div class="cal-grid-wrap">
        <div class="cal-head-row" style="grid-template-columns:${cols}">
          <div></div>
          ${days.map((d) => {
            const isT = ymd(d) === todayKey;
            return `<div class="cal-day-head ${isT ? 'today' : ''}">
              <span>${d.toLocaleDateString(locale(), { weekday: 'short' })}</span>
              <span class="cal-day-num">${d.getDate()}</span>
            </div>`;
          }).join('')}
        </div>
        <div class="cal-scroll">
          <div class="cal-body-grid" style="grid-template-columns:${cols};height:${(endH - startH) * hourH}px">
            <div class="cal-time-col">${Array.from({ length: endH - startH }, (_, h) => `<div class="cal-hour-lbl">${String(startH + h).padStart(2, '0')}:00</div>`).join('')}</div>
            ${days.map((d, i) => {
              const isT = ymd(d) === todayKey;
              return `<div class="cal-day-col ${isT ? 'today' : ''}">
                ${layoutDay(byDay[i], startH, endH, hourH).map(calEventHtml).join('')}
                ${isT && nowTop >= 0 && nowTop <= (endH - startH) * hourH ? `<div class="cal-now-line" style="top:${nowTop}px"></div>` : ''}
              </div>`;
            }).join('')}
          </div>
        </div>
      </div>`;
    }

    const label = ui.calMode === 'month'
      ? ui.calAnchor.toLocaleDateString(locale(), { month: 'long', year: 'numeric' })
      : `${mon.toLocaleDateString(locale(), { month: 'short', day: 'numeric' })} – ${new Date(mon.getTime() + (daysCount - 1) * 86400000).toLocaleDateString(locale(), { month: 'short', day: 'numeric', year: 'numeric' })}`;

    return `
      <header class="page-head">
        <h2>${esc(label)}</h2>
        <div class="row-gap">
          <button class="btn btn-sm btn-quiet" aria-expanded="${ui.calSetup}" onclick="W.toggleCalSetup()">${S.config.ics_calendar_url ? 'Calendar feed' : 'Connect a calendar'}</button>
          <div class="segmented">
            ${[['workweek', 'Work week'], ['week', 'Week'], ['month', 'Month']].map(([id, name]) => `<button class="seg-btn ${ui.calMode === id ? 'active' : ''}" aria-pressed="${ui.calMode === id}" onclick="W.setCalMode('${id}')">${name}</button>`).join('')}
          </div>
          <button class="btn btn-sm" onclick="W.calToday()">Today</button>
          <button class="icon-btn" title="Previous" aria-label="Previous" onclick="W.calShift(-1)">${IC.left}</button>
          <button class="icon-btn" title="Next" aria-label="Next" onclick="W.calShift(1)">${IC.right}</button>
        </div>
      </header>
      ${ui.calSetup ? `<section class="card cal-setup">
        <div class="row-gap" style="flex-wrap:nowrap">
          <input id="icsUrlInput" class="input" aria-label="Calendar link" value="${esc(S.config.ics_calendar_url || '')}" placeholder="Paste the .ics link from Google, Outlook or Teams" />
          <button class="btn btn-primary" ${S.ics_syncing ? 'disabled' : ''} onclick="W.syncIcs()">${S.ics_syncing ? 'Syncing…' : 'Sync'}</button>
          <button class="btn" onclick="W.loadIcsFile()">Open file</button>
        </div>
        <div class="row-gap">
          ${switchLabel('Only show a date range', ui.calRangeOn, 'W.toggleCalRange()')}
          ${ui.calRangeOn ? `<input type="date" class="input" style="width:140px" aria-label="From" value="${ui.calStart}" onchange="W.setCalStart(this.value)" />
            <input type="date" class="input" style="width:140px" aria-label="To" value="${ui.calEnd}" onchange="W.setCalEnd(this.value)" />` : ''}
          ${(S.meetings || []).length <= 1 ? `<button class="btn btn-sm" onclick="W.seedSample()">Add sample week</button>` : ''}
        </div>
      </section>` : ''}
      ${calBody}`;
  };

  // ================= ASK VIEW =================
  const ASK_IDEAS = ['What is still pending, and who has it?', 'What did we decide in the last meeting?', 'Summarize this week'];

  const renderAskView = () => {
    const chat = S.chat || [];
    const waiting = chat.some((e) => !e.answer_html && !e.error);
    const titleOf = (id) => S.meetings.find((m) => m.id === id)?.title;
    const attached = ui.askMeetings.filter(titleOf);
    const when = (m) => `${t(dayLabel(m.created_at))}, ${hhmm(new Date(m.created_at))}`;
    const find = ui.askFind.trim().toLowerCase();
    const found = S.meetings.filter((m) => !find || m.title.toLowerCase().includes(find) || when(m).toLowerCase().includes(find)).slice(0, 80);

    const turns = chat.map((e, i) => `<article class="ask-turn">
      <div class="ask-question">
        <p class="selectable" translate="no">${esc(e.question)}</p>
        ${e.attached.length ? `<small translate="no">${e.attached.map(titleOf).filter(Boolean).map(esc).join(', ')}</small>` : ''}
      </div>
      ${e.answer_html ? `<div class="md selectable" translate="no">${e.answer_html}</div>
        <div class="ask-foot">
          ${e.sources.filter(titleOf).map((id) => `<button class="source" translate="no" onclick="W.openMeeting('${id}')">${IC.doc}<span>${esc(titleOf(id))}</span></button>`).join('')}
          <small translate="no">${esc(e.meta)}</small>
          <button class="link" onclick="W.copyAnswer(this)">Copy</button>
        </div>`
      : e.error ? `<div class="ask-failed" role="alert"><p class="selectable" translate="no">${esc(t(e.error))}</p>
        ${i === chat.length - 1 && needsSignIn() ? signIn(S.config.ai_provider) : `<div class="row-gap">${i === chat.length - 1 ? '<button class="btn btn-sm" onclick="W.askAgain()">Try again</button>' : ''}<button class="btn btn-sm" onclick="W.openSettingsTab('ai')">Change model</button></div>`}</div>`
      : '<p class="ask-waiting" role="status"><span class="pulse-dot"></span>Reading your meetings…</p>'}
    </article>`).join('');

    return `
      <div class="page-head">
        <h2>Ask</h2>
        ${chat.length ? '<button class="btn btn-sm" onclick="W.newChat()">New chat</button>' : ''}
      </div>
      <div class="ask-thread">
        ${turns || `<div class="empty">
          <h3>Ask your meetings anything</h3>
          <p>Waffle looks through your transcripts, notes and summaries, and your AI model answers from what it finds.</p>
          <div class="ask-ideas">${ASK_IDEAS.map((idea) => `<button class="chip" onclick="W.askIdea(this.textContent)">${idea}</button>`).join('')}</div>
        </div>`}
      </div>
      <div class="ask-box">
        ${ui.askPick ? `<div class="ask-pick">
          <input id="askFind" class="input" aria-label="Find a meeting" value="${esc(ui.askFind)}" placeholder="Find a meeting" oninput="W.setAskFind(this.value)" onkeydown="if(event.key==='Escape')W.toggleAskPick()" />
          <div class="ask-pick-list">
            ${found.map((m) => `<label class="ask-pick-row"><input type="checkbox" ${attached.includes(m.id) ? 'checked' : ''} onchange="W.attachMeeting('${m.id}')" /><span translate="no">${esc(m.title)}</span><small>${when(m)}</small></label>`).join('') || '<p class="hub-note">No meeting has that name.</p>'}
          </div>
        </div>` : ''}
        <textarea id="askInput" rows="1" aria-label="Question" placeholder="Ask about your meetings" oninput="W.setAskInput(this.value)" onkeydown="if(event.key==='Enter'&&!event.shiftKey){event.preventDefault();W.askAi()}">${esc(ui.askInput)}</textarea>
        <div class="ask-tools">
          <button class="btn btn-sm" aria-expanded="${ui.askPick}" onclick="W.toggleAskPick()">${ui.askPick ? 'Done' : `${IC.plus} Attach meetings`}</button>
          ${attached.map((id) => `<span class="source"><span translate="no">${esc(titleOf(id))}</span><button aria-label="Remove" title="Remove" onclick="W.attachMeeting('${id}')">${IC.close}</button></span>`).join('') || '<small>Searching all meetings</small>'}
          <button class="link ask-model" title="Change model" onclick="W.openSettingsTab('ai')">${esc(aiModel())}</button>
          <button class="btn btn-primary ask-send" title="Ask" aria-label="Ask" ${waiting || S.ai_busy ? 'disabled' : ''} onclick="W.askAi()">${IC.up}</button>
        </div>
      </div>`;
  };

  // ================= OTHER AI APPS THAT READ THE MEETINGS =================
  // An app is only shown as connected while the meetings are shared. Connecting one shares them.
  const appRows = () => {
    const linked = (app) => app.connected && S.config.share_with_ai_apps;
    const row = (app) => {
      const busy = S.ai_app_busy === app.id;
      const on = linked(app);
      const about = S.ai_app_failed === app.id ? '<small class="warn">That did not work. Try “Another app” in Settings → AI.</small>'
        : !on ? '' : `<small>${{
          'claude-desktop': 'Quit Claude from the icon next to the clock and open it again',
          codex: 'Quit ChatGPT and open it again. In Codex, a new chat is enough',
        }[app.id] || 'Open a new chat in it'}</small>`;
      return `<div class="provider-card ${on ? 'active' : ''}">
        <span><span translate="no">${esc(app.name)}</span> ${on ? '<span class="pill pill-matcha">Connected</span>' : ''}${about}</span>
        <button class="btn btn-sm ${on ? 'btn-quiet' : 'btn-primary'}" ${S.ai_app_busy ? 'disabled' : ''} onclick="W.setAiApp('${app.id}',${!on})">${busy ? 'One moment…' : on ? 'Disconnect' : 'Connect'}</button>
      </div>`;
    };
    return S.ai_apps.map(row).join('') + (S.ai_apps.some(linked) ? `<div class="app-try"><span>Try asking: <q>${t('What did we decide in my last meeting?')}</q><small>The app may ask for your permission the first time.</small></span><button class="btn btn-sm" onclick="W.copyText(this.parentElement.querySelector('q').textContent)">Copy</button></div>` : '');
  };

  const appsCard = () => {
    const on = S.config.share_with_ai_apps;
    const setup = JSON.stringify({ mcpServers: { waffle: { command: S.app_exe, args: ['--mcp'] } } }, null, 2);
    return `<div class="card">
      <h3>Your meetings in other AI apps</h3>
      ${toggleRow('Let AI apps read your meetings', 'They can search and read, but not change anything. What they read is sent to the company behind the app', on, `W.patchCfg({share_with_ai_apps:${!on}})`)}
      <div class="app-list">
        ${appRows()}
        <button class="disclosure" aria-expanded="${ui.otherApp}" onclick="W.toggleOtherApp()">${ui.otherApp ? IC.down : IC.right}<span>Another app</span></button>
        ${ui.otherApp ? `<div class="app-other">
          <p>Cursor, LM Studio and most AI apps can add an “MCP server”. Paste this into the app’s MCP settings:</p>
          <pre class="selectable" translate="no">${esc(setup)}</pre>
          <div class="row-gap"><button class="btn btn-sm" onclick="W.copyText(this.closest('.app-other').querySelector('pre').textContent)">Copy</button></div>
          <small>Websites such as chatgpt.com cannot reach your computer, so this works only with apps installed on it.</small>
        </div>` : ''}
      </div>
    </div>`;
  };

  // The same offer during setup and, once, to people who already use Waffle.
  const appsOffer = () => `
      <div>
        <h2>Ask your AI apps about your meetings</h2>
        <p>Connect the ones you want. They can search and read your meetings, but not change anything. What they read is sent to the company behind the app.</p>
      </div>
      <div class="app-list">${appRows()}</div>
      <small>You can change this later in Settings → AI. It also has the steps for other apps.</small>`;

  // ================= UNIFIED, MINIMAL-FRICTION SETTINGS VIEW =================
  // ================= AI SETUP (first run, Settings and failed answers) =================
  const AI_PLANS = {
    ClaudeSubscription: 'Uses the Claude plan you already have',
    CodexSubscription: 'Uses the ChatGPT plan you already have',
    AntigravitySubscription: 'Uses your Google account',
    GeminiCliSubscription: 'Uses your Google account',
  };
  // Where each service's key is kept.
  const AI_KEYS = {
    OpenRouterApi: 'openrouter_api_key', AnthropicApi: 'anthropic_api_key', OpenAiApi: 'openai_api_key',
    GeminiApi: 'gemini_api_key', GroqLlmApi: 'groq_api_key', CustomOpenAiLlm: 'custom_llm_api_key',
  };
  const AI_LOCAL = ['LocalLlamaCpp', 'OllamaLocal', 'LmStudioLocal'];
  const aiName = (kind) => S.ai_providers.find((p) => p.id === kind)?.label || '';
  // 'ready', 'signed_out', 'missing' or, while a plan is being connected, 'connecting'.
  const aiState = (kind) => {
    if (S.connecting?.kind === kind) return 'connecting';
    if (AI_KEYS[kind]) {
      const local = kind === 'CustomOpenAiLlm' && /:\/\/(127\.0\.0\.1|localhost)\b/.test(S.config.custom_llm_url);
      return local || (S.config[AI_KEYS[kind]] || '').trim() ? 'ready' : 'missing';
    }
    return S.connected_providers.find((p) => p.kind === kind)?.state || 'missing';
  };
  // In the first run no AI is used until the person picks one, which also turns on automatic names.
  const aiPicked = () => (S.config.onboarding_completed || S.config.auto_name_meetings ? S.config.ai_provider : '');
  const aiInUse = () => (aiState(aiPicked()) === 'ready' ? aiPicked() : '');
  const needsSignIn = () => ['signed_out', 'connecting'].includes(aiState(S.config.ai_provider));
  const aiGroup = (kind) => (AI_KEYS[kind] ? 'key' : AI_LOCAL.includes(kind) ? 'local' : kind);
  const aiOpen = () => ui.aiOpen ?? aiGroup(aiPicked());
  const aiKeyKind = () => ui.aiKey || (AI_KEYS[aiPicked()] ? aiPicked() : 'OpenRouterApi');
  const aiLocalKind = () => ui.aiLocal || (AI_LOCAL.includes(aiPicked()) ? aiPicked() : 'LocalLlamaCpp');

  // Everything between "I have this plan" and a working one: install, sign in, wait, try again.
  const signIn = (kind) => {
    const state = aiState(kind), name = aiName(kind);
    const terminal = `<button class="btn btn-sm btn-quiet" onclick="W.connectAi('${kind}',true)">Sign in with a terminal</button>`;
    if (state === 'connecting') {
      return `<div class="check-line" role="status"><span class="pulse-dot"></span>${{
        installing: 'Installing. This usually takes a minute or two.',
        browser: 'Finish the sign-in in your browser. Waffle continues by itself.',
        terminal: 'Finish the sign-in in the window that opened. Waffle continues by itself.',
      }[S.connecting.stage]}</div>
        <div class="row-gap"><button class="btn btn-sm" onclick="W.cancelConnect()">Cancel</button>${S.connecting.stage === 'browser' ? terminal : ''}</div>`;
    }
    const failed = S.connect_error?.kind === kind;
    return `${failed ? `<div class="check-line failed" role="alert">${esc(S.connect_error.message)}</div>`
      : `<p>${state === 'missing' ? `Waffle installs ${S.connected_providers.find((p) => p.kind === kind)?.app}, the official app for it, then your browser opens to sign in.` : 'Your browser opens to sign in.'}</p>`}
      <div class="row-gap"><button class="btn btn-sm btn-primary" onclick="W.connectAi('${kind}')">${state === 'missing' ? 'Install and sign in' : `Sign in to ${name}`}</button>${failed && state !== 'missing' ? terminal : ''}</div>`;
  };

  const aiReady = (kind) => {
    if (kind !== aiPicked()) return `<button class="btn btn-sm btn-primary" onclick="W.useAi('${kind}')">Use ${aiName(kind)}</button>`;
    const models = inSetup() ? modelPicker(kind) : `<div class="grid-2">${aiModelSelect()}</div>${aiModelNote()}`;
    return `${checkLine('ai', kind, 'W.checkAi()')}${kind === 'LocalLlamaCpp' ? '' : models}
      ${S.config.onboarding_completed ? '' : '<button class="link" onclick="W.dropAi()">Set up without AI</button>'}`;
  };

  const aiSelect = (label, kinds, chosen, action) => `<select class="select" aria-label="${label}" onchange="${action}(this.value)">
    ${kinds.map((id) => `<option value="${id}" ${id === chosen ? 'selected' : ''}>${esc(aiName(id))}</option>`).join('')}</select>`;

  const aiKeyBody = () => {
    const kind = aiKeyKind(), custom = kind === 'CustomOpenAiLlm';
    return `<div class="key-row">
        ${aiSelect('Service', Object.keys(AI_KEYS), kind, 'W.setAiKey')}
        <input id="aiKeyInput" type="password" class="input" aria-label="API key" value="${esc(S.config[AI_KEYS[kind]] || '')}" placeholder="Paste your API key" onchange="W.saveAiKey(this.value)" />
      </div>
      ${custom ? `<input id="aiUrlInput" class="input" aria-label="Address" value="${esc(S.config.custom_llm_url)}" placeholder="https://…/v1/chat/completions" onchange="W.saveAiUrl('custom_llm_url',this.value)" />` : ''}
      ${aiState(kind) === 'ready' ? aiReady(kind) : custom ? '' : `<div class="row-gap"><button class="btn btn-sm" onclick="W.openKeyPage('${kind}')">Get a key</button><small>Opens ${esc(aiName(kind))} in your browser</small></div>`}`;
  };

  const offlineModels = () => S.plugins.filter((p) => p.category === 'Local Summary Model (GGUF)');
  const aiOfflineBody = () => {
    const engine = plugin('llama-cpp-engine');
    const rows = offlineModels().filter((p) => p.installed || !p.name.endsWith('(older)'));
    return `<p>Nothing leaves this computer. A summary takes seconds for a short meeting and a few minutes for a long one.</p>
      ${rows.map((p) => {
        const on = aiPicked() === 'LocalLlamaCpp' && S.config.ai_model === p.install_rel_path.split('/').pop();
        return `<div class="provider-card ${on && p.installed ? 'active' : ''}">
          <span>${esc(p.name)} <small>${esc(p.size_label)}</small></span>
          ${p.progress_stage != null ? dlBar(p, 'Downloading') : `<div class="row-gap">
            ${on && p.installed && engine.installed ? '' : `<button class="btn btn-sm" onclick="W.usePlugin('${p.id}')">${p.installed ? 'Use' : 'Download and use'}</button>`}
            ${p.installed ? `<button class="btn btn-sm btn-quiet" onclick="W.removePlugin('${p.id}')">Remove</button>` : ''}</div>`}
        </div>`;
      }).join('')}
      ${engine.progress_stage != null ? dlBar(engine, 'AI engine') : ''}`;
  };

  const aiLocalBody = () => {
    const kind = aiLocalKind(), ready = aiState(kind) === 'ready';
    const url = { OllamaLocal: 'ollama_url', LmStudioLocal: 'lm_studio_url' }[kind];
    return `${aiSelect('App', AI_LOCAL, kind, 'W.setAiLocal')}
      ${url ? `<input id="aiUrlInput" class="input" aria-label="Address" value="${esc(S.config[url])}" onchange="W.saveAiUrl('${url}',this.value)" />` : aiOfflineBody()}
      ${ready && (url || kind === aiPicked()) ? aiReady(kind) : ''}
      ${url && !ready ? `<p>${aiName(kind)} is not running. Open it, then check again.</p><div><button class="btn btn-sm" onclick="W.rescanProviders()">Check again</button></div>` : ''}`;
  };

  const aiSetup = () => {
    const open = aiOpen(), using = aiGroup(aiInUse());
    const card = (id, title, detail, state, body) => {
      const [label, look] = id === using ? ['In use', 'pill-matcha'] : { connecting: ['Connecting', 'pill-amber'], signed_out: ['Signed out', id === aiPicked() ? 'pill-berry' : ''], ready: ['Ready', ''] }[state] || [];
      return `<div class="ai-card ${id === using ? 'active' : ''}">
        <button class="ai-head" aria-expanded="${id === open}" onclick="W.openAi('${id}')">
          <span><strong>${title}</strong><small>${detail}</small></span>
          ${label ? `<span class="pill ${look}">${label}</span>` : ''}${id === open ? IC.down : IC.right}
        </button>
        ${id === open ? `<div class="ai-body">${body()}</div>` : ''}
      </div>`;
    };
    // Gemini CLI is the older of Google's two apps, so it is listed only where it is installed.
    return `<div class="choice-list">
      ${Object.entries(AI_PLANS).filter(([kind]) => kind !== 'GeminiCliSubscription' || aiState(kind) !== 'missing')
        .map(([kind, detail]) => card(kind, aiName(kind), detail, aiState(kind), () => (aiState(kind) === 'ready' ? aiReady(kind) : signIn(kind)))).join('')}
      ${card('key', 'API key', 'OpenRouter, Anthropic, OpenAI, Gemini, Groq or your own server', '', aiKeyBody)}
      ${card('local', 'On this computer', 'Free and private, with an offline model, Ollama or LM Studio', '', aiLocalBody)}
    </div>`;
  };

  // ---------------- AI model of the chosen provider ----------------
  const aiPresets = (kind) => S.ai_providers.find((p) => p.id === kind)?.models || [];
  const aiList = () => (S.ai_models.provider === S.config.ai_provider ? S.ai_models : { models: [] });
  // Asks the provider which models it has now, unless that is already known or it has no key yet.
  const loadAiModels = (again) => {
    const provider = S.config.ai_provider;
    if (S.ai_models.loading || (!again && S.ai_models.provider === provider)) return;
    if (aiState(provider) !== 'ready' && provider !== 'OpenRouterApi') return; // OpenRouter's list is public
    S.ai_models = { provider, loading: true, models: [], error: '' };
    send('list_ai_models');
  };
  const optionText = (m) => t(m.name) + (m.detail ? `, ${m.detail}` : '');

  const aiModelSelect = () => {
    const list = aiList();
    const models = list.models.length ? list.models : aiPresets(S.config.ai_provider);
    const chosen = S.config.ai_model || S.ai_providers.find((p) => p.id === S.config.ai_provider)?.default_model || '';
    const known = models.some((m) => m.id === chosen);
    const label = `<div class="field-label">Model</div>`;
    if (models.length <= 40) {
      return `<div>${label}<select class="select" translate="no" aria-label="Model" onchange="W.pickAiModel(this)">
        ${known ? '' : `<option value="${esc(chosen)}" selected>${esc(chosen ? aiModel() : t('Choose a model'))}</option>`}
        ${models.map((m) => `<option value="${esc(m.id)}" ${m.id === chosen ? 'selected' : ''}>${esc(optionText(m))}</option>`).join('')}
        <option value="?">${t('Another model…')}</option>
      </select></div>`;
    }
    const find = ui.aiFind.trim().toLowerCase();
    const found = models.filter((m) => !find || m.id.toLowerCase().includes(find) || m.name.toLowerCase().includes(find)).slice(0, 60);
    return `<div>${label}<div class="input ai-chosen" translate="no">${esc(aiModel())}</div></div>
      <div style="grid-column:1/-1">
        <input id="aiFind" class="input" aria-label="Find a model" value="${esc(ui.aiFind)}" placeholder="Find a model" oninput="W.setAiFind(this.value)" />
        <div class="model-list" role="listbox" aria-label="Models" translate="no">
          ${found.map((m) => `<button class="model-opt ${m.id === chosen ? 'selected' : ''}" role="option" aria-selected="${m.id === chosen}" onclick="W.patchCfg({ai_model:${arg(m.id)}})">
            <span>${esc(t(m.name))} <small>${esc(m.id)}</small></span><small>${esc(m.detail)}</small></button>`).join('') || `<p class="hub-note">${t('No model has that name.')}</p>`}
        </div>
      </div>`;
  };

  const aiModelNote = () => {
    const list = aiList();
    if (S.config.ai_provider === 'LocalLlamaCpp') return '';
    if (list.loading) return '<small role="status">Asking for the newest models…</small>';
    if (list.error && !aiPresets(S.config.ai_provider).length) return `<small>It didn't answer. Check that it is running. <button class="link" onclick="W.reloadAiModels()">Try again</button></small>`;
    if (list.error) return `<small>Couldn't get the newest models, so these are the usual ones. <button class="link" onclick="W.reloadAiModels()">Try again</button> <span translate="no">(${esc(list.error)})</span></small>`;
    return list.models.length ? '<small>This is what your account or app offers right now. <button class="link" onclick="W.reloadAiModels()">Check again</button></small>' : '';
  };

  // Notice above Settings when a newer version is out.
  const updateReady = () => Boolean(S.update_info?.update_available);
  const updatePostponed = () => ui.updateLater === S.update_info.latest_version && !S.update_installing;
  const renderUpdateCard = () => {
    if (!updateReady() || updatePostponed()) return '';
    const button = S.update_installing ? 'Updating...' : S.is_recording ? 'Stop recording to update' : 'Update and restart';
    return `
      <div class="update-card" role="status">
        <div class="update-card-head">
          <strong>Update available</strong>
          ${S.update_installing ? '' : `<button class="icon-btn" title="Later" aria-label="Later" onclick="W.postponeUpdate()">${IC.close}</button>`}
        </div>
        <span>Waffle ${esc(S.update_info.latest_version)}, you have ${esc(S.app_version)}</span>
        <button class="btn btn-sm btn-primary" ${S.update_installing || S.is_recording ? 'disabled' : ''} onclick="W.installUpdate()">${button}</button>
      </div>`;
  };

  const renderSettingsView = () => {
    const c = S.config;
    const masked = ui.showKeys ? 'text' : 'password';
    const activeSttInfo = S.stt_providers.find((p) => p.id === c.provider) || S.stt_providers[0];

    let tabHtml = '';
    if (ui.settingsTab === 'speech') {
      // Progressive disclosure: show ONLY the credential/setup needed for the active Speech provider!
      let sttAuthHtml = '';
      if (c.provider === 'Groq') {
        sttAuthHtml = `<div style="display:flex;gap:8px;align-items:center">
          <input type="${masked}" class="input" value="${esc(c.groq_api_key || '')}" placeholder="Groq API Key (gsk_...)" onchange="W.patchCfg({groq_api_key:this.value})" />
          <button class="btn btn-sm" onclick="W.toggleShowKeys()">${ui.showKeys ? 'Hide' : 'Reveal'}</button>
        </div>`;
      } else if (c.provider === 'Deepgram') {
        sttAuthHtml = `<div style="display:flex;gap:8px;align-items:center">
          <input type="${masked}" class="input" value="${esc(c.deepgram_api_key || '')}" placeholder="Deepgram API Key (dg_...)" onchange="W.patchCfg({deepgram_api_key:this.value})" />
          <button class="btn btn-sm" onclick="W.toggleShowKeys()">${ui.showKeys ? 'Hide' : 'Reveal'}</button>
        </div>`;
      } else if (c.provider === 'OpenAI') {
        sttAuthHtml = `<div style="display:flex;gap:8px;align-items:center">
          <input type="${masked}" class="input" value="${esc(c.openai_api_key || '')}" placeholder="OpenAI API Key (sk-...)" onchange="W.patchCfg({openai_api_key:this.value})" />
          <button class="btn btn-sm" onclick="W.toggleShowKeys()">${ui.showKeys ? 'Hide' : 'Reveal'}</button>
        </div>`;
      } else if (c.provider === 'CustomOpenAI') {
        sttAuthHtml = `<div class="grid-2">
          <input class="input" value="${esc(c.custom_endpoint_url || '')}" placeholder="Endpoint URL" onchange="W.patchCfg({custom_endpoint_url:this.value})" />
          <input type="${masked}" class="input" value="${esc(c.custom_api_key || '')}" placeholder="API Key (optional)" onchange="W.patchCfg({custom_api_key:this.value})" />
        </div>`;
      }

      tabHtml = `
        <div class="card" style="display:flex;flex-direction:column;gap:14px">
          <h3>Transcription</h3>
          <div class="grid-3">
            <div>
              <div class="field-label">Engine</div>
              <select class="select" onchange="W.setSttProvider(this.value)">
                ${S.stt_providers.map((p) => `<option value="${p.id}" ${c.provider === p.id ? 'selected' : ''}>${esc(p.label)}</option>`).join('')}
              </select>
            </div>
            ${c.provider === 'LocalWhisper' ? '' : `<div>
              <div class="field-label">Model</div>
              <select class="select" onchange="W.patchCfg({model:this.value})">
                ${(activeSttInfo?.models || []).map((m) => `<option value="${esc(m)}" ${c.model === m ? 'selected' : ''}>${esc(m)}</option>`).join('')}
              </select>
            </div>`}
            <div>
              <div class="field-label">Language</div>
              ${languageSelect()}
            </div>
          </div>
          ${sttAuthHtml}
        </div>
        <div class="card">
          <h3>Languages you speak in meetings</h3>
          ${spokenChips()}
          <small>Pick the ones you use. When Waffle detects the language, it only looks for these.</small>
        </div>
        ${voicesCard()}
        ${c.provider === 'LocalWhisper' ? `<div class="card">
          <h3>Speech models</h3>
          ${speechModels()}
        </div>` : ''}`;
    } else if (ui.settingsTab === 'ai') {
      tabHtml = `
        <div class="card">
          <h3>AI for names, summaries and answers</h3>
          ${aiSetup()}
        </div>

        <div class="card">
          <h3>What AI does</h3>
          ${toggleRow('Name meetings automatically', 'When you stop, the start of the transcript is sent to the model above', c.auto_name_meetings, `W.patchCfg({auto_name_meetings:${!c.auto_name_meetings}})`)}
          <div class="toggle-row"><span>Language of names and summaries<small>Applies the next time one is written</small></span>${aiLanguageSelect()}</div>
          ${toggleRow('Use memory in answers', 'Adds related facts from earlier meetings', c.use_memory_in_ai, `W.patchCfg({use_memory_in_ai:${!c.use_memory_in_ai}})`)}
          ${toggleRow('Remember decisions and tasks', 'Saved to Memory when you write a summary', c.auto_extract_memory_on_summary, `W.patchCfg({auto_extract_memory_on_summary:${!c.auto_extract_memory_on_summary}})`)}
          ${toggleRow('Use earlier meetings in summaries', 'Claude and Antigravity can open them while they write one for Waffle', c.share_meetings_dir_with_plan_cli, `W.patchCfg({share_meetings_dir_with_plan_cli:${!c.share_meetings_dir_with_plan_cli}})`)}
        </div>
        ${appsCard()}`;
    } else {
      const upd = S.update_info;
      tabHtml = `
        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px;margin-bottom:10px">
            <div style="display:flex;align-items:center;gap:8px">
              <span style="font-weight:650;font-size:14px">Waffle App</span>
              <span class="pill pill-amber">v${esc(S.app_version || '0.6.0')}</span>
              <span class="pill ${S.is_installed_app ? 'pill-matcha' : 'pill-indigo'}">${S.is_installed_app ? 'Installed' : 'Portable'}</span>
            </div>
            <div style="display:flex;gap:6px;flex-wrap:wrap">
              ${upd?.update_available
                ? `<button class="btn btn-sm btn-matcha" ${S.update_installing || S.is_recording ? 'disabled' : ''} onclick="W.installUpdate()">${S.update_installing ? 'Updating...' : `Update v${esc(upd.latest_version)}`}</button>`
                : `<button class="btn btn-sm" ${S.update_checking ? 'disabled' : ''} onclick="W.checkUpdates()">${IC.refresh} ${S.update_checking ? 'Checking...' : 'Check for updates'}</button>`}
            </div>
          </div>
          ${toggleRow('Start with Windows', 'Opens quietly in the system tray', Boolean(S.run_at_startup), `W.setRunAtStartup(${!S.run_at_startup})`)}
          <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:10px;padding-top:10px;border-top:1px solid var(--border)">
            <button class="btn btn-sm btn-primary" onclick="W.installApp()">${S.is_installed_app ? 'Repair shortcuts' : 'Install'}</button>
            <button class="btn btn-sm" onclick="W.openDataFolder()">${IC.folder} Data folder</button>
            <button class="btn btn-sm" onclick="W.openSetupGuide()">Setup guide</button>
            <button class="btn btn-sm" onclick="W.setView('benchmarks')">Benchmarks</button>
            <button class="btn btn-sm" style="margin-left:auto;color:var(--berry)" onclick="W.quitApp()">Quit</button>
          </div>
        </div>
        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
            <h3>Appearance</h3>
            <button class="btn btn-sm" onclick="W.toggleTheme()">${S.config.dark_mode ? `${IC.sun} Light` : `${IC.moon} Dark`}</button>
          </div>
          <div class="toggle-row" style="cursor:default"><span>Language of the app</span>
            <select class="select" style="width:180px" aria-label="Language of the app" onchange="W.setUiLanguage(this.value)">${UI_LANGUAGES.map(([id, name]) => `<option value="${id}" ${uiLang() === id ? 'selected' : ''}>${name}</option>`).join('')}</select></div>
          <div class="palette-grid">
            ${(S.palettes || []).map((pal) => {
              const active = resolvePalette(c.theme_palette) === pal.id;
              return `<button class="palette-card ${active ? 'active' : ''}" onclick="W.patchCfg({theme_palette:'${pal.id}'})">
                <div class="swatch-strip">${pal.swatches.map((hex) => `<span class="swatch-dot" style="background:${hex}"></span>`).join('')}</div>
                <div style="font-size:12.5px;font-weight:650;color:var(--text)">${esc(pal.name)}</div>
              </button>`;
            }).join('')}
          </div>
        </div>
        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
            <h3>Audio</h3>
            <button class="btn btn-sm" onclick="W.refreshDevices()">${IC.refresh} Refresh</button>
          </div>
          <div class="grid-2">
            <div><div class="field-label">Record</div>${sourceSelect()}</div>
            <div><div class="field-label">Your name</div><input class="input" value="${esc(c.local_user_name || 'You')}" onchange="W.patchCfg({local_user_name:this.value})" /></div>
            <div><div class="field-label">Microphone</div>
              <select class="select" onchange="W.patchCfg({selected_mic_device:this.value||null})">
                <option value="">Default (${esc(S.devices.default_input || 'None')})</option>
                ${(S.devices.input_devices || []).map((d) => `<option value="${esc(d)}" ${c.selected_mic_device === d ? 'selected' : ''}>${esc(d)}</option>`).join('')}
              </select>
            </div>
            <div><div class="field-label">Speaker output</div>
              <select class="select" onchange="W.patchCfg({selected_system_device:this.value||null})">
                <option value="">Default (${esc(S.devices.default_output || 'None')})</option>
                ${(S.devices.output_loopback_devices || []).map((d) => `<option value="${esc(d)}" ${c.selected_system_device === d ? 'selected' : ''}>${esc(d)}</option>`).join('')}
              </select>
            </div>
          </div>
        </div>
        <div class="card">
          <h3>Automation</h3>
          ${toggleRow('Detect calls', 'Shows the recorder bar when a Zoom, Teams or Meet call starts', c.auto_detect_meetings, `W.patchCfg({auto_detect_meetings:${!c.auto_detect_meetings}})`)}
          ${toggleRow('Stop when the call ends', 'Saves the recording for you', c.auto_stop_on_call_end, `W.patchCfg({auto_stop_on_call_end:${!c.auto_stop_on_call_end}})`)}
          ${toggleRow('Read speaker names', 'Takes them from the call window', c.read_speaker_names_uia, `W.patchCfg({read_speaker_names_uia:${!c.read_speaker_names_uia}})`)}
          ${toggleRow('Remove echo', 'Drops lines your microphone picked up from the speakers', c.echo_suppression, `W.patchCfg({echo_suppression:${!c.echo_suppression}})`)}
          ${toggleRow('Keep running when closed', 'Closing the window hides Waffle in the tray', c.minimize_to_tray_on_close, `W.patchCfg({minimize_to_tray_on_close:${!c.minimize_to_tray_on_close}})`)}
          ${toggleRow('Start as the recorder bar', 'Opens the small bar instead of this window', c.start_in_mini_popup, `W.patchCfg({start_in_mini_popup:${!c.start_in_mini_popup}})`)}
          ${toggleRow('Save audio', 'Needed to transcribe a meeting again', c.save_local_audio, `W.patchCfg({save_local_audio:${!c.save_local_audio}})`)}
          ${c.save_local_audio ? `<div class="toggle-row" style="cursor:default">
            <div><div>Keep audio for</div><small>Transcripts are kept until you delete them</small></div>
            <select class="select" style="width:155px;padding:6px 10px;font-size:12px" onchange="W.patchCfg({wav_retention_days:Number(this.value)})">
              <option value="3" ${(c.wav_retention_days ?? 7) === 3 ? 'selected' : ''}>3 days</option>
              <option value="7" ${(c.wav_retention_days ?? 7) === 7 ? 'selected' : ''}>7 days</option>
              <option value="14" ${(c.wav_retention_days ?? 7) === 14 ? 'selected' : ''}>14 days</option>
              <option value="30" ${(c.wav_retention_days ?? 7) === 30 ? 'selected' : ''}>30 days</option>
              <option value="0" ${(c.wav_retention_days ?? 7) === 0 ? 'selected' : ''}>Forever</option>
            </select>
          </div>` : ''}
        </div>`;
    }

    return `
      <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:10px">
        <h2>Settings</h2>
        <div class="segmented">
          <button class="seg-btn ${ui.settingsTab === 'speech' ? 'active' : ''}" onclick="W.setSettingsTab('speech')">Speech</button>
          <button class="seg-btn ${ui.settingsTab === 'ai' ? 'active' : ''}" onclick="W.setSettingsTab('ai')">AI</button>
          <button class="seg-btn ${ui.settingsTab === 'audio' ? 'active' : ''}" onclick="W.setSettingsTab('audio')">App and audio</button>
        </div>
      </div>
      <div class="workspace-scroll">${tabHtml}</div>`;
  };

  const toggleRow = (title, desc, on, onclick) =>
    `<button class="toggle-row" role="switch" aria-checked="${Boolean(on)}" onclick="${onclick}"><span><span>${title}</span><small>${desc}</small></span><span class="switch ${on ? 'on' : ''}"></span></button>`;

  // ================= MEMORY VAULT VIEW =================
  const plain = (text) => text.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
  const memDate = (iso) => {
    const d = new Date(iso);
    const year = d.getFullYear() === new Date().getFullYear() ? {} : { year: 'numeric' };
    return `<small class="mem-date">${d.toLocaleDateString(locale(), { month: 'short', day: 'numeric', ...year })}</small>`;
  };
  const MEM_KINDS = { Person: 'Person', Fact: 'Fact', Decision: 'Decision', ActionItem: 'Task' };
  const isTask = (e) => e.kind === 'ActionItem';

  // The full list is asked for when the page opens or the memory changes, and dropped on leaving:
  // it is the one thing here that keeps growing.
  const syncMemory = () => {
    if (ui.view !== 'memory' || S.window_mode === 'mini') { ui.mem = null; ui.memAsked = 0; return; }
    if (ui.memAsked === S.memory.version) return;
    ui.memAsked = S.memory.version;
    send('list_memory');
  };

  const memActions = (edit, forget) => `<span class="mem-actions">
    <button class="icon-btn" title="Edit" aria-label="Edit" onclick="${edit}">${IC.edit}</button>
    <button class="icon-btn danger" title="Forget" aria-label="Forget" onclick="${forget}">${IC.trash}</button></span>`;

  const renderMemEntry = (e, owner) => {
    if (ui.memEdit?.id === e.id) return `<div class="mem-entry"><textarea id="memEditBox" class="input mem-edit" aria-label="Edit" oninput="W.setMemEdit(this.value)" onkeydown="if(event.key==='Enter'&&!event.shiftKey){event.preventDefault();W.saveMemEdit()}if(event.key==='Escape')W.editMem()">${esc(ui.memEdit.text)}</textarea>
      <button class="btn btn-sm btn-primary" onclick="W.saveMemEdit()">Save</button><button class="btn btn-sm" onclick="W.editMem()">Cancel</button></div>`;
    const source = S.meetings.find((m) => m.id === e.source_meeting_id);
    return `<div class="mem-entry ${e.completed ? 'done' : ''}">
      ${isTask(e) ? `<input type="checkbox" aria-label="Done" ${e.completed ? 'checked' : ''} onchange="W.toggleMemDone('${e.id}')" />` : ''}
      <div class="mem-body"><p translate="no">${esc(e.content)}</p>
        <div class="mem-meta">${owner ? `<span translate="no">${esc(owner)}</span>` : `<span>${MEM_KINDS[e.kind]}</span>`}${source ? `<button class="link" translate="no" title="Open the meeting" onclick="W.openMeeting('${source.id}')">${esc(source.title)}</button>` : ''}${e.previous && !owner ? `<span class="mem-before"><span>Before:</span> <span translate="no">${esc(e.previous)}</span></span>` : ''}</div>
      </div>
      ${memActions(`W.editMem('${e.id}')`, `W.delMem('${e.id}')`)}${memDate(e.updated_at || e.created_at)}
    </div>`;
  };

  const renderTopic = (topic) => {
    const open = ui.memOpen === topic.name;
    const told = topic.entries.filter((e) => !isTask(e));
    const gist = (topic.person && told.find((e) => e.kind === 'Person')) || told[0] || topic.entries.find((e) => !e.completed) || topic.entries[0];
    const name = ui.memName?.from === topic.name
      ? `<div class="mem-row"><input id="memNameBox" class="input" aria-label="Name" value="${esc(ui.memName.to)}" oninput="W.setMemName(this.value)" onkeydown="if(event.key==='Enter')W.saveMemName();if(event.key==='Escape')W.renameTopic()" />
          <button class="btn btn-sm btn-primary" onclick="W.saveMemName()">Save</button><button class="btn btn-sm" onclick="W.renameTopic()">Cancel</button></div>`
      : `<div class="mem-row"><button class="mem-open" aria-expanded="${open}" onclick="W.openTopic(${arg(topic.name)})"><strong translate="no">${esc(topic.name)}</strong><span class="mem-gist" translate="no">${open ? '' : esc(gist.content)}</span></button>
          ${memActions(`W.renameTopic(${arg(topic.name)})`, `W.forgetTopic(${arg(topic.name)})`)}${memDate(topic.updated)}</div>`;
    return name + (open ? `<div class="mem-page">${topic.entries.map((e) => renderMemEntry(e)).join('')}</div>` : '');
  };

  const renderMemSection = (id, title, items, render, extra = '') => {
    if (!items.length) return '';
    const open = !ui.memShut[id] || Boolean(ui.memSearch.trim());
    const shown = 10 + (ui.memMore[id] || 0);
    return `<section class="mem-section">
      <div class="mem-head"><button class="disclosure" aria-expanded="${open}" onclick="W.toggleMemSection('${id}')">${open ? IC.down : IC.right}<span>${title}</span><small>${items.length}</small></button>${open ? extra : ''}</div>
      ${open ? items.slice(0, shown).map(render).join('') : ''}
      ${open && items.length > shown ? `<button class="link mem-more" onclick="W.moreMem('${id}')">Show ${Math.min(50, items.length - shown)} more</button>` : ''}
    </section>`;
  };

  const renderMemoryView = () => {
    const q = plain(ui.memSearch.trim());
    const has = (text) => !q || plain(text).includes(q);
    const topics = ui.mem?.topics || [];
    const tasks = topics.flatMap((topic) => topic.entries.filter((e) => isTask(e) && (has(topic.name) || has(e.content))).map((e) => ({ e, owner: topic.name })));
    // Tasks are listed by who owns them, so someone known only for a task is a person too.
    const about = topics.filter((topic) => topic.entries.some((e) => !e.completed) && (has(topic.name) || topic.entries.some((e) => has(e.content))));
    const isPerson = (topic) => topic.person || topic.entries.every(isTask);
    const task = ({ e, owner }) => renderMemEntry(e, owner);
    const add = ui.memNew;
    const sections = [
      renderMemSection('tasks', 'Tasks', tasks.filter((x) => !x.e.completed), task),
      renderMemSection('people', 'People', about.filter(isPerson), renderTopic),
      renderMemSection('topics', 'Topics', about.filter((topic) => !isPerson(topic)), renderTopic),
      renderMemSection('done', 'Done tasks', tasks.filter((x) => x.e.completed), task, '<button class="link" onclick="W.clearDoneTasks()">Forget all</button>'),
    ].join('');
    return `
      <div class="mem-title">
        <h2>Memory</h2>
        ${S.memory.can_undo ? '<button class="link" onclick="W.undoMemory()">Undo last change</button>' : ''}
      </div>
      <div class="mem-tools">
        <input id="memSearch" class="input" value="${esc(ui.memSearch)}" placeholder="Search memory" aria-label="Search memory" oninput="W.setMemSearch(this.value)" />
        <button class="btn" aria-expanded="${Boolean(add)}" onclick="W.toggleMemNew()">${add ? 'Cancel' : `${IC.plus} Add`}</button>
      </div>
      ${add ? `<div class="card mem-new">
        <select class="select" aria-label="Type" onchange="W.setMemNew('kind',this.value)">${Object.entries(MEM_KINDS).map(([k, label]) => `<option value="${k}" ${add.kind === k ? 'selected' : ''}>${label}</option>`).join('')}</select>
        <input id="memSubj" class="input" value="${esc(add.subject)}" placeholder="Person or topic" aria-label="Person or topic" oninput="W.setMemNew('subject',this.value)" />
        <input id="memContent" class="input" value="${esc(add.content)}" placeholder="What should Waffle remember?" aria-label="What to remember" oninput="W.setMemNew('content',this.value)" onkeydown="if(event.key==='Enter')W.addMemory()" />
        <button class="btn btn-primary" onclick="W.addMemory()">Save</button>
      </div>` : ''}
      <div class="workspace-scroll">
        ${sections || (!ui.mem ? '' : `<div class="empty">${topics.length ? 'Nothing in memory matches.' : 'Nothing saved yet. Write a summary for a meeting, or tell Waffle something below.'}</div>`)}
        ${S.known_voices.length ? `<div class="card">
          <div class="voices-head"><h3>Voices</h3><button class="link" onclick="W.forgetVoice()">Forget all</button></div>
          <div class="voice-chips">${S.known_voices.map((p) => `<span class="voice-chip"><span translate="no">${esc(p.name)}</span><button class="icon-btn danger" title="Forget this voice" aria-label="Forget this voice" onclick="W.forgetVoice(${arg(p.id)},${arg(p.name)})">${IC.close}</button></span>`).join('')}</div>
          ${S.config.voice_memory ? '' : '<small>Voice memory is off, so these are not being used.</small>'}
        </div>` : ''}
      </div>
      <div class="ask-box mem-ask">
        <textarea id="memAsk" rows="1" aria-label="Tell Waffle what to remember, correct or forget" placeholder="Tell Waffle what to remember, correct or forget" oninput="W.setMemAsk(this.value)" onkeydown="if(event.key==='Enter'&&!event.shiftKey){event.preventDefault();W.changeMemory()}">${esc(ui.memAsk)}</textarea>
        <button class="btn btn-primary ask-send" title="Send" aria-label="Send" ${S.ai_busy ? 'disabled' : ''} onclick="W.changeMemory()">${IC.up}</button>
      </div>`;
  };

  // ================= BENCHMARKS VIEW =================
  const renderBenchmarksView = () => {
    const r = S.benchmark_report;
    return `
      <div style="display:flex;justify-content:space-between;align-items:center">
        <h2>Benchmarks</h2>
        <button class="btn btn-primary" onclick="W.runBench()">Run Benchmark</button>
      </div>
      <div class="workspace-scroll">
        ${!r ? `<div class="card" style="text-align:center;padding:42px"><button class="btn btn-primary" onclick="W.runBench()">Run the benchmark</button></div>` : `
          <div class="grid-4">
            <div class="card"><div class="section-micro" style="padding:0">DSP + FLAC Speed</div><div style="font-size:22px;font-weight:700;color:var(--matcha);margin:4px 0">${Math.round(r.realtime_speed_factor)}x RT</div><div style="font-size:11.5px;color:var(--text-3)">${r.total_pipeline_wall_ms.toFixed(0)} ms CPU / 5 min</div></div>
            <div class="card"><div class="section-micro" style="padding:0">Bandwidth Saved</div><div style="font-size:22px;font-weight:700;color:var(--amber);margin:4px 0">${r.flac_bandwidth_saved_pct.toFixed(1)}%</div><div style="font-size:11.5px;color:var(--text-3)">${r.flac_total_compression_ratio.toFixed(1)}x FLAC reduction</div></div>
            <div class="card"><div class="section-micro" style="padding:0">Memory BM25 (500)</div><div style="font-size:22px;font-weight:700;color:var(--indigo);margin:4px 0">${r.memory_bm25_500_query_ms.toFixed(2)} ms</div><div style="font-size:11.5px;color:var(--text-3)">Pure-Rust local recall</div></div>
            <div class="card"><div class="section-micro" style="padding:0">Waffle RAM</div><div style="font-size:22px;font-weight:700;margin:4px 0">${Math.round(S.rss_mb || r.process_rss_mb)} MB</div><div style="font-size:11.5px;color:var(--text-3)">app process only</div></div>
          </div>`}
        <div class="card"><h3>Speech models</h3>${speechModels()}</div>
      </div>`;
  };

  // ================= FIRST-RUN SETUP =================
  const OB_STEPS = ['language', 'spoken', 'speech', 'ai', 'apps', 'finish'];
  const inSetup = () => ui.guide || !S.config.onboarding_completed;
  const offeringApps = () => !inSetup() && !S.config.ai_apps_offered && !S.is_recording && S.ai_apps.length > 0;

  const OB_STT_KEYS = { Groq: 'groq_api_key', Deepgram: 'deepgram_api_key', OpenAI: 'openai_api_key' };
  const plugin = (id) => (S.plugins || []).find((p) => p.id === id);
  const obKeyOk = () => Boolean((S.config[OB_STT_KEYS[ui.obCloud]] || '').trim());

  // Result of trying the key or plan for real. `retry` is the action behind "Check again".
  const checkLine = (what, provider, retry) => {
    const r = S.checks?.[what];
    if (!r || r.provider !== provider) return `<div class="check-line"><button class="link" onclick="${retry}">Check that it works</button></div>`;
    if (r.state === 'checking') return '<div class="check-line" role="status"><span class="pulse-dot"></span>Checking. This can take a few seconds.</div>';
    if (r.state === 'ok') return '<div class="check-line ok" role="status">Working</div>';
    return `<div class="check-line failed" role="alert"><span>${esc(t(r.message))}</span> <button class="link" onclick="${retry}">Check again</button></div>`;
  };
  // A plan's default model may not be available to this account; offer others when the check fails.
  const modelPicker = (kind) => {
    const models = aiList().models.length ? aiList().models : aiPresets(kind);
    if (models.length < 2 || models.length > 40 || (S.checks?.ai?.state !== 'failed' && models[0].id === S.config.ai_model)) return '';
    return `<select class="select" translate="no" aria-label="Model" onchange="W.setAiModel(this.value)">${models.map((m) => `<option value="${esc(m.id)}" ${S.config.ai_model === m.id ? 'selected' : ''}>${esc(optionText(m))}</option>`).join('')}</select>`;
  };
  const obChoice = (on, title, detail, onclick, aside = '') => `<button class="choice-card ${on ? 'active' : ''}" role="radio" aria-checked="${on}" onclick="${onclick}">
    <span><strong>${esc(title)}</strong><small>${esc(detail)}</small></span>${aside}</button>`;
  const dlName = (p) => (p.category === 'Local Speech Runtime' ? 'Speech engine' : p.speech?.title || p.name);
  const obDownloads = () => (S.plugins || []).filter((p) => p.progress_stage != null).map((p) => dlBar(p, dlName(p))).join('');

  // ---------------- Speech models (setup and Settings) ----------------
  const isSpeechModel = (p) => p.category === 'Local Speech Model';
  const activeSpeech = () => (S.plugins || []).find((p) => isSpeechModel(p) && p.install_rel_path.endsWith(`/${S.config.model}`));
  const speechName = () => (S.config.provider === 'LocalWhisper' ? activeSpeech()?.speech?.title : '') || S.config.model;
  const speechReady = (p) => Boolean(p?.installed && plugin(p.install_rel_path.endsWith('.gguf') ? 'transcribe-cpp-engine' : 'whisper-cpp-engine')?.installed);
  const seconds = (ms) => `${(ms / 1000).toFixed(ms < 9950 ? 1 : 0)} s`;
  // Mistakes in the person's main language, or in the first language that was measured.
  const mistakes = (p) => {
    const rows = p.speech?.errors || [];
    return rows.find(([l]) => l === S.config.spoken_languages[0]) || rows[0];
  };
  const missingLanguages = (known) => S.config.spoken_languages.filter((l) => !known.includes(l));
  const joinNames = (codes) => new Intl.ListFormat([uiLang()]).format(codes.map(languageInText));

  const spokenChips = () => {
    const picked = S.config.spoken_languages;
    const every = [...new Set((S.plugins || []).flatMap((p) => p.speech?.languages || []))]
      .map((code) => [code, languageName(code)])
      .filter(([code, name]) => name.toLowerCase() !== code) // Windows has no name for a few of them
      .sort((a, b) => a[1].localeCompare(b[1], uiLang()))
      .map(([code]) => code);
    const shown = ui.allLanguages ? every : [...new Set([...COMMON_LANGUAGES, ...picked])];
    return `<div class="chips" role="group" aria-label="Languages">
      ${shown.map((c) => `<button class="chip ${picked.includes(c) ? 'on' : ''}" aria-pressed="${picked.includes(c)}" translate="no" onclick="W.toggleSpoken('${c}')">${esc(languageName(c))}</button>`).join('')}
      <button class="chip chip-more" onclick="W.toggleAllLanguages()">${ui.allLanguages ? 'Fewer languages' : 'More languages'}</button>
    </div>`;
  };

  const speechDetails = (p) => {
    const info = p.speech;
    const test = S.speech_tests[p.id];
    const fact = (name, value) => `<dt>${name}</dt><dd translate="no">${value}</dd>`;
    return `<div class="model-details">
      <dl>
        ${info ? fact('Made by', esc(info.maker)) + fact('License', esc(info.license)) + fact('Languages', esc(info.languages.length > 40 ? String(info.languages.length) : joinNames(info.languages))) : ''}
        ${info?.errors.length ? fact('Wrong words per 100', info.errors.map(([l, e]) => `${esc(languageName(l))} ${e}`).join(', ')) : ''}
        ${test ? fact('On this computer', `${seconds(test.clip_ms)} / 11 s, ${test.memory_mb} MB, ${test.backend === 'CPU' ? 'CPU' : 'GPU'}`) : ''}
        ${fact('File', `<span class="selectable">${esc(p.install_rel_path.split('/').pop())}</span>`)}
      </dl>
      ${p.installed ? `<div class="row-gap">
        <button class="btn btn-sm" ${S.speech_testing || !speechReady(p) ? 'disabled' : ''} onclick="W.testSpeech('${esc(p.id)}')">${S.speech_testing === p.id ? 'Testing…' : test ? 'Test again' : 'Test on this computer'}</button>
        <button class="btn btn-sm" onclick="W.removePlugin('${esc(p.id)}')">Remove</button>
      </div>` : ''}
    </div>`;
  };

  // Two models are recommended when the accurate one knows every language the person picked.
  const speechBadge = (id) => {
    const label = id === S.accurate_speech ? 'Recommended: accurate'
      : id !== S.recommended_speech ? '' : S.accurate_speech ? 'Recommended: fast' : 'Recommended';
    return label && `<span class="pill pill-matcha">${label}</span>`;
  };

  // In setup the button only chooses; in Settings it switches at once.
  const speechRow = (p, choosing) => {
    const info = p.speech;
    const test = S.speech_tests[p.id];
    const open = ui.openModel === p.id;
    const chosen = choosing ? ui.obStt === 'offline' && obModelId() === p.id : S.config.provider === 'LocalWhisper' && activeSpeech()?.id === p.id;
    const missing = info ? missingLanguages(info.languages) : [];
    const phrase = test ? (test.clip_ms * 12) / 11 : info?.phrase_ms;
    const memory = test?.memory_mb || info?.memory_mb;
    const wrong = mistakes(p);
    const downloading = p.progress_stage != null;
    const about = missing.length ? `<span class="warn">Does not know ${esc(joinNames(missing))}</span>`
      : info ? `${info.languages.length} languages` : p.id.startsWith('hub:') ? 'From Hugging Face' : 'Older version';
    const action = downloading ? 'Downloading' : choosing ? (chosen ? 'Chosen' : 'Choose') : chosen ? 'In use' : p.installed ? 'Use' : 'Download';
    return `<div class="model-row ${chosen ? 'active' : ''}">
      <div class="model-line">
        <button class="model-name" aria-expanded="${open}" onclick="W.openModel('${esc(p.id)}')">
          <span><strong translate="no">${esc(info?.title || p.name)}</strong>${speechBadge(p.id)}</span>
          <small>${about}</small>
        </button>
        <span class="num">${esc(p.size_label)}</span>
        <span class="num">${phrase ? seconds(phrase) : '–'}</span>
        <span class="num">${memory ? `${memory} MB` : '–'}</span>
        <span class="num">${wrong ? wrong[1] : '–'}</span>
        <button class="btn btn-sm ${chosen ? 'btn-matcha' : ''}" ${chosen || downloading ? 'disabled' : ''} onclick="${choosing ? 'W.setObModel' : 'W.usePlugin'}('${esc(p.id)}')">${action}</button>
      </div>
      ${downloading ? dlBar(p, 'Downloading') : ''}
      ${open ? speechDetails(p) : ''}
    </div>`;
  };

  const hubItem = (m) => {
    const open = ui.hubRepo === m.repo;
    const files = S.hub_files[m.repo];
    const missing = m.languages.length ? missingLanguages(m.languages) : [];
    const [owner, name] = m.repo.split('/');
    const version = (file) => (/-(BF16|F16|F32|Q\w+)\.gguf$/i.exec(file) || [])[1] || file;
    const size = (bytes) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.round(bytes / 1e6)} MB`);
    return `<div class="hub-item">
      <button class="model-name" aria-expanded="${open}" onclick="W.openHubRepo(${arg(m.repo)})">
        <strong translate="no">${esc(name.replace(/-gguf$/i, ''))}</strong>
        <small><span translate="no">${esc(owner)}</span>, <span>${m.downloads.toLocaleString(locale())} downloads</span>${m.license ? `, <span translate="no">${esc(m.license)}</span>` : ''}</small>
        ${missing.length ? `<small class="warn">Does not know ${esc(joinNames(missing))}</small>` : ''}
      </button>
      ${open ? `<div class="hub-files">
        ${!files ? '<span class="hub-note">Loading versions…</span>' : files.map((f) => `<div class="hub-file"><span translate="no">${esc(version(f.file))}</span><span class="num">${size(f.size)}</span>
          <button class="btn btn-sm" onclick="W.useHub(${arg(m.repo)},${arg(f.file)},${f.size})">Download</button></div>`).join('')}
        <small>Q8 is close to the original. Q4 is smaller and makes a few more mistakes.</small>
        <button class="link" onclick="W.openHubPage(${arg(m.repo)})">Read about it on Hugging Face</button>
      </div>` : ''}
    </div>`;
  };
  const hubSection = () => (!ui.hubOpen ? '<div><button class="btn btn-sm" onclick="W.openHub()">Find more on Hugging Face</button></div>' : `<div class="hub">
      <div class="key-row hub-search">
        <input id="hubQuery" class="input" aria-label="Search Hugging Face" placeholder="Search Hugging Face" value="${esc(ui.hubQuery)}" oninput="W.setHubQuery(this.value)" onkeydown="if(event.key==='Enter')W.searchHub()" />
        <select class="select" aria-label="Order" onchange="W.setHubNewest(this.value==='new')"><option value="top">Most downloaded</option><option value="new" ${ui.hubNewest ? 'selected' : ''}>Newest</option></select>
      </div>
      <small>Every model listed here runs in Waffle, but only the ones above have been tested.</small>
      <div class="hub-list">${S.hub_loading ? '<p class="hub-note">Searching…</p>' : S.hub_models.length ? S.hub_models.map(hubItem).join('') : '<p class="hub-note">Nothing found.</p>'}</div>
    </div>`);

  const voicesCard = () => {
    const model = plugin('speaker-model');
    const parts = [model, plugin('transcribe-cpp-engine')];
    const coming = parts.filter((p) => p.progress_stage != null);
    const c = S.config;
    return `<div class="card">
      <h3>Who is speaking</h3>
      ${parts.every((p) => p.installed) ? `
        ${toggleRow('Tell voices apart', 'Several people can share one microphone. Names appear about half a minute after the words', c.separate_voices, `W.patchCfg({separate_voices:${!c.separate_voices}})`)}
        ${c.separate_voices ? toggleRow('Names while people speak', 'A little less exact, and needs a graphics chip. Without one it keeps about three processor cores busy during the whole meeting', c.quick_voices, `W.patchCfg({quick_voices:${!c.quick_voices}})`) : ''}
        ${c.separate_voices ? toggleRow('Remember voices', 'Suggests who is speaking when someone you named is in another meeting. Voiceprints stay on this computer, encrypted', c.voice_memory, `W.setVoiceMemory(${!c.voice_memory})`) : ''}
        ${c.voice_memory && plugin('voiceprint-model').progress_stage != null ? dlBar(plugin('voiceprint-model'), 'Voice memory') : ''}
        <div><button class="btn btn-sm" onclick="W.removePlugin('speaker-model')">Remove</button></div>`
      : coming.length ? coming.map((p) => dlBar(p, dlName(p))).join('') : `
        <p>Tells apart several people who share one microphone. It runs on this computer.</p>
        <div><button class="btn btn-sm" onclick="W.getVoiceModel()">Download, ${esc(model.size_label)}</button></div>`}
    </div>`;
  };

  const speechModels = (choosing = false) => {
    const rows = (S.plugins || []).filter((p) => isSpeechModel(p) && (p.speech || p.installed || p.progress_stage != null));
    return `<div class="model-table">
        <div class="model-line model-head"><span>Model</span><span class="num">Size</span><span class="num">Speed</span><span class="num">Memory</span><span class="num">Mistakes</span><span></span></div>
        ${rows.map((p) => speechRow(p, choosing)).join('')}
      </div>
      <small class="model-note">Speed is the time to write down 12 seconds of speech. Mistakes are wrong words per 100. Speed and memory come from our test laptop until you test a model on this computer.</small>
      ${toggleRow('Use the graphics chip', 'Often faster, but takes more memory', S.config.speech_on_gpu, `W.patchCfg({speech_on_gpu:${!S.config.speech_on_gpu}})`)}
      ${hubSection()}`;
  };

  const obLanguage = () => `
      <div>
        <h2>${ui.guide ? 'Set up Waffle' : 'Welcome to Waffle'}</h2>
        <p>Which language should Waffle use?</p>
      </div>
      <div class="lang-choices" role="radiogroup" aria-label="Language of the app">
        ${UI_LANGUAGES.map(([id, name]) => `<button class="choice-card ${uiLang() === id ? 'active' : ''}" role="radio" aria-checked="${uiLang() === id}" translate="no" lang="${id}" onclick="W.setUiLanguage('${id}')"><strong>${name}</strong></button>`).join('')}
      </div>`;

  const obSpoken = () => `
      <div>
        <h2>Which languages do you speak in meetings?</h2>
        <p>Pick every one you use. Waffle recommends a speech model that knows them.</p>
      </div>
      ${spokenChips()}`;

  // The recommended ones follow the languages, which can still change.
  const obModelId = () => (ui.obModel === 'accurate' ? S.accurate_speech : ui.obModel) || S.recommended_speech;

  const obSpeech = () => {
    const c = S.config;
    const field = OB_STT_KEYS[ui.obCloud];
    const fact = (value, label) => `<span><strong>${value}</strong><small>${label}</small></span>`;
    const pick = (id, about) => {
      const p = plugin(id);
      const on = ui.obStt === 'offline' && obModelId() === id;
      const wrong = mistakes(p);
      return `<button class="choice-card pick ${on ? 'active' : ''}" role="radio" aria-checked="${on}" onclick="W.setObModel('${id === S.accurate_speech ? 'accurate' : ''}')">
        <span class="pick-head"><span translate="no">${esc(p.speech.title)}</span>${speechBadge(id)}</span>
        <small>${about}</small>
        <span class="pick-facts">
          ${fact(esc(p.size_label), p.installed ? 'installed' : 'to download')}
          ${fact(seconds(p.speech.phrase_ms), 'to write 12 s of speech')}
          ${wrong ? fact(wrong[1], 'wrong words per 100') : ''}
          ${fact(`${p.speech.memory_mb} MB`, 'memory while listening')}
        </span>
      </button>`;
    };
    return `
      <div>
        <h2>Choose a speech model</h2>
        <p>It writes down what is said. It runs on this computer, so audio never leaves your PC.</p>
      </div>
      ${S.accurate_speech
        ? pick(S.accurate_speech, 'Fewer mistakes, but slower and takes more memory') + pick(S.recommended_speech, 'Fast and light, but makes a few more mistakes')
        : pick(S.recommended_speech, `Best fit for ${esc(joinNames(c.spoken_languages))}`)}
      <small>Another 127 MB runs the model and tells apart people who share one microphone.</small>
      <button class="disclosure" aria-expanded="${ui.obAdvanced}" onclick="W.toggleObAdvanced()">${ui.obAdvanced ? IC.down : IC.right}<span>Advanced settings</span></button>
      ${ui.obAdvanced ? `<div class="advanced">
        ${speechModels(true)}
        ${obChoice(ui.obStt === 'cloud', 'Use a cloud service instead', 'Needs your own API key, and audio is sent to them.', "W.setObStt('cloud')")}
        ${ui.obStt === 'cloud' ? `<div class="choice-more">
          <div class="key-row">
            <select class="select" aria-label="Service" onchange="W.setObCloud(this.value)">${Object.keys(OB_STT_KEYS).map((id) => `<option ${ui.obCloud === id ? 'selected' : ''}>${id}</option>`).join('')}</select>
            <input id="obSttKey" type="password" class="input" aria-label="API key" value="${esc(c[field] || '')}" placeholder="Paste your API key" onchange="W.saveObSttKey(this.value)" />
          </div>
          ${obKeyOk() ? checkLine('stt', ui.obCloud, 'W.checkStt()') : `<button class="btn btn-sm" onclick="W.openKeyPage('${ui.obCloud}')">Get a key</button>`}
        </div>` : ''}
      </div>` : ''}`;
  };

  const obAi = () => `
      <div>
        <h2>Add an AI for summaries</h2>
        <p>Optional. It names your meetings, writes summaries and answers questions. Transcripts are sent to the one you choose.</p>
      </div>
      ${aiSetup()}
      ${obDownloads()}`;

  const obFinish = () => {
    const c = S.config;
    const downloads = obDownloads();
    const offlineOk = speechReady(plugin(obModelId()));
    const cloudOk = obKeyOk() && S.checks?.stt?.state !== 'failed';
    const sttOk = ui.obStt === 'cloud' ? cloudOk : offlineOk;
    const kind = aiPicked();
    const aiCheck = S.checks?.ai?.provider === kind ? S.checks.ai.state : '';
    // `step` is where to fix it.
    const row = (name, value, state, step) => `<div class="recap-row"><span>${name}</span><span>${esc(value)}</span>${step && state === 'Needs attention' ? `<button class="btn btn-sm" onclick="W.obGo('${step}')">Fix</button>` : ''}<span class="pill ${state === 'Ready' ? 'pill-matcha' : state === 'Needs attention' ? 'pill-berry' : ''}">${state}</span></div>`;
    const sttRow = ui.obStt === 'cloud'
      ? row('Transcription', ui.obCloud, cloudOk ? 'Ready' : 'Needs attention')
      : row('Transcription', plugin(obModelId())?.speech?.title || plugin(obModelId())?.name || '', offlineOk ? 'Ready' : downloads ? 'Downloading' : 'Needs attention');
    const state = aiState(kind);
    const aiRow = S.connecting ? row('AI', aiName(S.connecting.kind), 'Connecting')
      : !kind || state === 'missing' ? row('AI', 'None', 'Off')
      : row('AI', aiName(kind), state === 'signed_out' || aiCheck === 'failed' ? 'Needs attention' : { ok: 'Ready', checking: 'Checking' }[aiCheck] || 'Not checked', 'ai');
    return `
      <div>
        <h2>${downloads ? 'Almost ready' : sttOk ? 'Ready for your first meeting' : 'Transcription is not ready yet'}</h2>
        <p>${downloads ? 'The download continues in the background, so you can open Waffle now.' : !sttOk ? 'Waffle can record without it, but nothing will be written down until this is fixed.' : 'Press Record when a meeting starts. You can change all of this in Settings.'}</p>
      </div>
      <div class="recap">${sttRow}${aiRow}</div>
      ${downloads || sttOk ? '' : `<div><button class="btn btn-sm" onclick="${ui.obStt === 'cloud' ? 'W.checkStt()' : 'W.downloadObModel()'}">${ui.obStt === 'cloud' ? 'Check the key again' : 'Download again'}</button></div>`}
      ${downloads}
      <div class="grid-2">
        <div><label class="field-label" for="obNameInput">Your name in transcripts</label>
          <input id="obNameInput" class="input" value="${esc(c.local_user_name || '')}" placeholder="You" onchange="W.patchCfg({local_user_name:this.value.trim()||'You'})" /></div>
        <div><span class="field-label">Appearance</span>
          <div class="look-row">
            ${(S.palettes || []).map((pal) => { const on = resolvePalette(c.theme_palette) === pal.id; return `<button class="look ${on ? 'active' : ''}" title="${esc(pal.name)}" aria-label="${esc(pal.name)}" aria-pressed="${on}" style="background:${pal.swatches[1]}" onclick="W.patchCfg({theme_palette:'${pal.id}'})"></button>`; }).join('')}
            <button class="btn btn-sm" onclick="W.toggleTheme()">${c.dark_mode ? `${IC.sun} Light` : `${IC.moon} Dark`}</button>
          </div></div>
      </div>
      <div>
        ${toggleRow('Start with Windows', 'Waits in the system tray', Boolean(S.run_at_startup), `W.setRunAtStartup(${!S.run_at_startup})`)}
        ${toggleRow('Notice when a call starts', 'Shows a small Record bar for Zoom, Teams or Meet', c.auto_detect_meetings, `W.patchCfg({auto_detect_meetings:${!c.auto_detect_meetings}})`)}
      </div>`;
  };

  const renderOnboarding = () => {
    const step = ui.obStep;
    const ob = OB_STEPS[step];
    const next = ob === 'speech' && ui.obStt === 'offline' && !speechReady(plugin(obModelId())) ? 'Download and continue'
      : ob === 'ai' && !aiInUse() && !S.connecting ? 'Continue without AI' : ob === 'finish' ? 'Open Waffle' : 'Continue';
    const blocked = (ob === 'spoken' && !S.config.spoken_languages.length) || (ob === 'speech' && ui.obStt === 'cloud' && !obKeyOk());
    return `
      <div class="onboard-backdrop">
        <div class="onboard-modal ${ob === 'speech' && ui.obAdvanced ? 'wide' : ''}" role="dialog" aria-modal="true" aria-label="Set up Waffle">
          <div class="onboard-steps" role="img" aria-label="Step ${step + 1} of ${OB_STEPS.length}">${OB_STEPS.map((_, i) => `<div class="onboard-bar ${step >= i ? 'done' : ''}"></div>`).join('')}</div>
          <div class="onboard-body">
            ${S.last_error ? `<div class="error-banner" role="alert"><span>${esc(S.last_error)}</span><button class="btn btn-sm" onclick="W.dismissError()">Dismiss</button></div>` : ''}
            ${{ language: obLanguage, spoken: obSpoken, speech: obSpeech, ai: obAi, apps: appsOffer, finish: obFinish }[ob]()}
          </div>
          <div class="onboard-foot">
            ${step ? '<button class="btn" onclick="W.obPrev()">Back</button>' : `<button class="btn btn-quiet" onclick="W.finishOnboarding()">${ui.guide ? 'Close' : 'Skip setup'}</button>`}
            <button class="btn btn-primary" ${blocked ? 'disabled' : ''} onclick="W.obNext()">${next}</button>
          </div>
        </div>
      </div>`;
  };

  const renderAppsOffer = () => `
      <div class="onboard-backdrop">
        <div class="onboard-modal" role="dialog" aria-modal="true" aria-label="Ask your AI apps about your meetings">
          <div class="onboard-body">${appsOffer()}</div>
          <div class="onboard-foot">
            <span></span>
            <button class="btn ${S.config.share_with_ai_apps ? 'btn-primary' : ''}" onclick="W.patchCfg({ai_apps_offered:true})">${S.config.share_with_ai_apps ? 'Done' : 'Not now'}</button>
          </div>
        </div>
      </div>`;

  // ================= MAIN SHELL RENDER =================
  const renderDashboard = () => {
    const q = ui.search.trim().toLowerCase();
    const filtered = (S.meetings || []).filter((m) =>
      !q
      || m.title.toLowerCase().includes(q)
      || (m.preview || '').toLowerCase().includes(q)
      || (m.segments || []).some((s) => s.text.toLowerCase().includes(q))
    );

    const viewHtml = ui.view === 'ask' ? renderAskView()
      : ui.view === 'meetings' ? renderMeetingView()
      : ui.view === 'calendar' ? renderCalendarView()
      : ui.view === 'memory' ? renderMemoryView()
      : ui.view === 'settings' ? renderSettingsView()
      : renderBenchmarksView();

    return `
      <div class="dash-shell">
        <div class="titlebar">
          <div class="titlebar-drag" data-drag ondblclick="W.toggleMax()">
            <div class="titlebar-brand" data-drag>${WAFFLE_LOGO(24, S.is_recording && !S.is_paused)}<span data-drag>Waffle</span></div>
            <span id="titlebarStatus" class="titlebar-status" data-drag>${esc(S.status_line)}</span>
          </div>
          <div class="titlebar-actions">
            <button class="icon-btn" title="Show the recorder bar" aria-label="Show the recorder bar" onclick="W.setMode('mini')">${IC.popout}</button>
            <button class="icon-btn" title="Switch light or dark" aria-label="Switch light or dark" onclick="W.toggleTheme()">${S.config.dark_mode ? IC.sun : IC.moon}</button>
            <button class="icon-btn" title="Minimize" aria-label="Minimize" onclick="W.minimize()">${IC.minus}</button>
            <button class="icon-btn" title="Maximize" aria-label="Maximize" onclick="W.toggleMax()">${IC.expand}</button>
            <button class="icon-btn danger" title="Hide to tray" aria-label="Hide to tray" onclick="W.hideTray()">${IC.close}</button>
          </div>
        </div>

        <div class="dash-body" ${inSetup() || offeringApps() ? 'inert' : ''}>
          <aside class="sidebar">
            ${!S.is_recording
              ? `<button class="btn btn-primary btn-main" onclick="W.recordNow()"><span class="rec-dot"></span>Record</button>`
              : `<div class="rec-actions">
                  <button class="btn btn-stop btn-main" onclick="W.stopRec()"><span class="stop-square"></span>Stop and save</button>
                  <button class="btn btn-main" title="${S.is_paused ? 'Resume' : 'Pause'}" aria-label="${S.is_paused ? 'Resume' : 'Pause'}" onclick="W.togglePause()">${S.is_paused ? IC.play : IC.pause}</button>
                </div>`}
            <div class="nav-group">
              <button class="nav-item ${ui.view === 'ask' ? 'active' : ''}" onclick="W.setView('ask')">${IC.chat}<span>Ask</span></button>
              <button class="nav-item ${ui.view === 'meetings' ? 'active' : ''}" onclick="W.setView('meetings')">${IC.doc}<span>Meetings</span></button>
              <button class="nav-item ${ui.view === 'calendar' ? 'active' : ''}" onclick="W.setView('calendar')">${IC.cal}<span>Calendar</span></button>
              <button class="nav-item ${ui.view === 'memory' ? 'active' : ''}" onclick="W.setView('memory')">${IC.brain}<span>Memory</span>${S.memory.open_tasks ? `<span class="nav-badge" title="Open tasks">${S.memory.open_tasks}</span>` : ''}</button>
            </div>
            <div class="search-box">
              ${IC.search}
              <input id="sidebarSearch" value="${esc(ui.search)}" placeholder="Search meetings" aria-label="Search meetings" oninput="W.setSearch(this.value)" />
            </div>
            <div class="list-head">
              <span>${q ? `${filtered.length} found` : 'Recent'}</span>
              <button class="icon-btn" title="Import a WAV file" aria-label="Import a WAV file" onclick="W.importWav()">${IC.upload}</button>
              <button class="icon-btn" title="New note" aria-label="New note" onclick="W.newMeeting()">${IC.plus}</button>
            </div>
            <div class="meeting-list">
              ${filtered.map((m, i) => {
                const isRt = S.retranscribing_meeting_id === m.id;
                const rtPct = isRt ? Math.max(2, Math.min(100, Math.round(S.retranscribe_progress?.pct || 2))) : 0;
                const day = dayLabel(m.created_at);
                const active = ui.view === 'meetings' && S.selected_meeting_id === m.id;
                return `${i === 0 || dayLabel(filtered[i - 1].created_at) !== day ? `<div class="day-label">${day}</div>` : ''}
                <div class="meeting-row ${active ? 'active' : ''}">
                  <button class="meeting-open" ${active ? 'aria-current="true"' : ''} title="${esc(m.title)}${m.duration_ms ? `, ${fmtDur(m.duration_ms)}` : ''}" onclick="W.openMeeting('${m.id}')">
                    ${isLive(m) ? '<span class="pulse-dot"></span>' : ''}
                    <span class="meeting-row-title">${esc(m.title)}</span>
                    <span class="meeting-row-meta" ${isRt ? `id="sideProgPct_${m.id}"` : ''}>${isRt ? `${rtPct}%` : hhmm(new Date(m.created_at))}</span>
                  </button>
                  <button class="meeting-del" title="Delete meeting" aria-label="Delete ${esc(m.title)}" onclick="W.delMeeting('${m.id}')">${IC.trash}</button>
                  ${isRt ? `<div class="sidebar-progress-track"><div id="sideProgFill_${m.id}" class="sidebar-progress-fill" style="width:${rtPct}%"></div></div>` : ''}
                </div>`;
              }).join('')}
            </div>
            <div class="sidebar-footer">
              ${renderUpdateCard()}
              <button class="nav-item ${ui.view === 'settings' ? 'active' : ''}" onclick="W.setView('settings')">${IC.sliders}<span>Settings</span>${updateReady() && updatePostponed() ? '<span class="nav-badge update-badge">Update</span>' : ''}</button>
            </div>
          </aside>

          <main class="main">
            <div class="main-inner ${(ui.view === 'ask' || ui.view === 'settings' || ui.view === 'memory' || ui.view === 'benchmarks') ? 'narrow' : ''}">
              ${S.last_error ? `<div class="error-banner"><span>${esc(S.last_error)}</span><div class="row-gap">${aiState(S.config.ai_provider) === 'signed_out' ? `<button class="btn btn-sm btn-primary" onclick="W.fixSignIn()">Sign in</button>` : ''}<button class="btn btn-sm" onclick="W.dismissError()">Dismiss</button></div></div>` : ''}
              ${S.language_warning ? `<div class="error-banner" style="background:var(--primary-soft);border-color:var(--primary);color:var(--text)"><span>⚠ ${esc(S.language_warning)}</span><button class="btn btn-sm btn-primary" onclick="W.switchMultilingual()">Switch model</button></div>` : ''}
              ${viewHtml}
            </div>
          </main>
        </div>
        ${inSetup() ? renderOnboarding() : offeringApps() ? renderAppsOffer() : ''}
      </div>`;
  };

  // Every render rebuilds the DOM, so scroll positions are carried over unless the page changed.
  const SCROLLERS = ['.ask-thread', '.ask-pick-list', '.hub-list', '.onboard-body', '.workspace-scroll', '.cal-scroll', '.cal-month-grid', '.meeting-list', '.model-list'];
  let lastPage = '';
  let lastChat = '';
  const render = () => {
    const root = document.getElementById('app');
    if (!root || !S) return;
    const page = [S.window_mode, ui.obStep, ui.view, ui.tab, ui.settingsTab, S.selected_meeting_id, ui.calMode, ymd(startOfWeek(ui.calAnchor))].join();
    const samePage = page === lastPage;
    const tops = SCROLLERS.map((q) => root.querySelector(q)?.scrollTop || 0);
    // While recording, the page follows the newest words unless the person has scrolled up to read.
    const reading = S.is_recording && samePage && ui.view === 'meetings' && ui.tab === 'document' && S.selected_meeting_id === S.recording_meeting_id && root.querySelector('.workspace-scroll');
    const follows = reading && reading.scrollHeight - reading.scrollTop - reading.clientHeight < 40;
    lastPage = page;
    const ae = document.activeElement;
    const focusId = (ae && (ae.id === 'askInput' || ae.id === 'askFind' || ae.id === 'aiFind' || ae.id === 'sidebarSearch' || ae.id === 'memSearch')) ? ae.id : null;
    const selPos = focusId ? ae.selectionStart : null;
    syncMemory();
    root.innerHTML = S.window_mode === 'mini' ? renderMini() : renderDashboard();
    Translate.page(root, uiLang());
    SCROLLERS.forEach((q, i) => {
      const el = root.querySelector(q);
      if (el && (samePage || q === '.meeting-list')) el.scrollTop = tops[i];
    });
    if (follows) { const el = root.querySelector('.workspace-scroll'); if (el) el.scrollTop = el.scrollHeight; }
    // A new question or answer comes into view from its start, so it can be read downwards.
    const chatNow = (S.chat || []).map((e) => `${e.question}${Boolean(e.answer_html || e.error)}`).join('|');
    if (chatNow !== lastChat || !samePage) root.querySelector('.ask-turn:last-child')?.scrollIntoView({ block: 'start' });
    lastChat = chatNow;
    const label = !samePage && root.querySelector('.cal-hour-lbl');
    if (label) {
      const firstShown = parseInt(label.textContent, 10);
      root.querySelector('.cal-scroll').scrollTop = Math.max(0, (calFirstHour - firstShown - 0.5) * label.offsetHeight);
    }
    if (focusId) {
      const nextEl = document.getElementById(focusId);
      if (nextEl) {
        nextEl.focus();
        if (typeof selPos === 'number') {
          try { nextEl.setSelectionRange(selPos, selPos); } catch {}
        }
      }
    }
  };

  // Drag handler for frameless custom titlebar & glass popover
  document.addEventListener('mousedown', (e) => {
    if (e.button === 0 && e.target.closest('[data-drag]') && !e.target.closest('button, input, select')) {
      send('drag_window');
    }
  });

  // Public UI actions exposed as `window.W`
  let noteSaveTimer = null;
  let hubTimer = null;
  window.W = {
    setMode: (mode) => send('set_window_mode', { mode }),
    toggleTheme: () => send('toggle_theme'),
    minimize: () => send('minimize_window'),
    toggleMax: () => send('toggle_maximize'),
    hideTray: () => send('hide_to_tray'),
    dismissError: () => send('dismiss_error'),
    startRec: () => send('start_recording'),
    recordNow: () => { ui.view = 'meetings'; ui.tab = 'document'; send('start_recording'); },
    togglePause: () => send('toggle_pause'),
    stopRec: () => send('stop_recording'),
    cycleMode: () => send('cycle_capture_mode'),
    setCaptureMode: (mode) => patchConfig({ capture_mode: mode }),
    importWav: () => send('import_wav'),
    retranscribe: () => {
      send('retranscribe_saved_audio', { language: ui.redo ? ui.redoLanguage || S.config.language : S.config.language });
      ui.redo = null; ui.redoLanguage = '';
    },
    toggleRedo: () => { const m = getActiveMeeting(); ui.redo = ui.redo === m.id ? null : m.id; ui.redoLanguage = ''; render(); },
    setRedoLanguage: (code) => { ui.redoLanguage = code; },
    setLiveLanguage: (language) => send('set_recording_language', { language }),
    getVoiceModel: () => { patchConfig({ separate_voices: true }); send('get_voice_model'); },
    cancelRetranscribe: () => send('cancel_retranscribe'),
    openFolder: () => send('open_meeting_folder'),
    exportMd: () => send('export_markdown'),
    copyText: (text) => send('copy_text', { text }),
    setAiApp: (id, on) => send('set_ai_app', { id, on }),
    toggleOtherApp: () => { ui.otherApp = !ui.otherApp; render(); },
    newMeeting: () => { ui.view = 'meetings'; ui.tab = 'document'; send('new_meeting'); },
    openMeeting: (id) => { ui.view = 'meetings'; ui.editSummary = false; send('select_meeting', { id }); },
    delMeeting: (id) => {
      const m = S.meetings.find((x) => x.id === id);
      const blank = !m.duration_ms && !m.segments?.length && !m.segment_count && !m.audio_file && !m.notes_markdown;
      if (blank || confirm(t(`Delete "${m.title}"? Its transcript, notes and audio can't be recovered.`))) send('delete_meeting', { id });
    },
    setView: (v) => {
      ui.view = v;
      if (v === 'settings') { send('rescan_providers'); W.setSettingsTab(ui.settingsTab); }
      if (v === 'ask') loadAiModels();
      render(); drawWave();
    },
    setTab: (t) => { ui.tab = t; render(); drawWave(); },
    setSettingsTab: (t) => {
      ui.settingsTab = t;
      if (t === 'ai') loadAiModels();
      render();
    },
    openSettingsTab: (t) => {
      ui.view = 'settings';
      ui.settingsTab = t;
      send('rescan_providers');
      if (t === 'ai') loadAiModels();
      render();
    },
    checkUpdates: () => send('check_updates'),
    installUpdate: () => send('install_update'),
    postponeUpdate: () => { ui.updateLater = S.update_info.latest_version; render(); },
    setRunAtStartup: (enabled) => send('set_run_at_startup', { enabled }),
    installApp: () => send('install_app_shortcuts'),
    openDataFolder: () => send('open_data_folder'),
    quitApp: () => send('quit_app'),
    setupSpeech: () => send('setup_speech'),
    switchMultilingual: () => send('switch_multilingual_stt'),
    openSetupGuide: () => {
      const c = S.config;
      ui.guide = true;
      ui.obStep = 0;
      ui.obStt = OB_STT_KEYS[c.provider] ? 'cloud' : 'offline';
      if (OB_STT_KEYS[c.provider]) ui.obCloud = c.provider;
      ui.obModel = activeSpeech()?.installed ? activeSpeech().id : '';
      ui.obAdvanced = ui.obStt === 'cloud' || Boolean(ui.obModel && ![S.recommended_speech, S.accurate_speech].includes(ui.obModel));
      ui.aiOpen = null;
      render();
    },
    obNext: () => {
      const ob = OB_STEPS[ui.obStep];
      if (ob === 'finish') { W.finishOnboarding(); return; }
      if (ob === 'language' && !S.config.spoken_languages.length) patchConfig({ spoken_languages: [...new Set([uiLang(), navigator.language.slice(0, 2)])].filter((l) => COMMON_LANGUAGES.includes(l)) });
      if (ob === 'speech') {
        if (ui.obStt === 'offline') W.downloadObModel();
        else if (S.config.provider !== ui.obCloud) W.saveObSttKey(S.config[OB_STT_KEYS[ui.obCloud]]);
        send('rescan_providers');
      }
      ui.obStep += OB_STEPS[ui.obStep + 1] === 'apps' && !S.ai_apps.length ? 2 : 1;
      render();
    },
    downloadObModel: () => send('setup_speech', { model_id: obModelId() }),
    obPrev: () => { ui.obStep -= OB_STEPS[ui.obStep - 1] === 'apps' && !S.ai_apps.length ? 2 : 1; render(); },
    obGo: (step) => { ui.obStep = OB_STEPS.indexOf(step); ui.aiOpen = null; render(); },
    setObStt: (choice) => { ui.obStt = choice; render(); },
    setObModel: (id) => { ui.obModel = id; ui.obStt = 'offline'; render(); },
    toggleObAdvanced: () => { ui.obAdvanced = !ui.obAdvanced; render(); },
    setUiLanguage: (ui_language) => { patchConfig({ ui_language }); render(); },
    toggleSpoken: (code) => {
      const now = S.config.spoken_languages;
      patchConfig({ spoken_languages: now.includes(code) ? now.filter((c) => c !== code) : [...now, code] });
      render();
    },
    toggleAllLanguages: () => { ui.allLanguages = !ui.allLanguages; render(); },
    openModel: (id) => { ui.openModel = ui.openModel === id ? '' : id; render(); },
    testSpeech: (id) => send('test_speech_model', { id }),
    openHub: () => { ui.hubOpen = true; W.searchHub(); },
    setHubQuery: (v) => { ui.hubQuery = v; clearTimeout(hubTimer); hubTimer = setTimeout(W.searchHub, 400); },
    setHubNewest: (v) => { ui.hubNewest = v; W.searchHub(); },
    searchHub: () => { clearTimeout(hubTimer); ui.hubRepo = ''; send('search_hub', { query: ui.hubQuery, newest: ui.hubNewest }); },
    openHubRepo: (repo) => {
      ui.hubRepo = ui.hubRepo === repo ? '' : repo;
      if (ui.hubRepo && !S.hub_files[repo]) send('hub_files', { repo });
      render();
    },
    useHub: (repo, file, size) => {
      ui.obModel = (S.plugins.find((p) => p.install_rel_path.endsWith(`/${file}`)) || { id: `hub:${file}` }).id;
      ui.obStt = 'offline';
      send('use_hub_model', { repo, file, size });
    },
    openHubPage: (repo) => send('open_hub_page', { repo }),
    setObCloud: (id) => { ui.obCloud = id; render(); },
    saveObSttKey: (value) => {
      const key = value.trim();
      const field = OB_STT_KEYS[ui.obCloud];
      const model = S.stt_providers.find((p) => p.id === ui.obCloud)?.default_model;
      patchConfig(key ? { provider: ui.obCloud, model, language: 'auto', [field]: key } : { [field]: '' });
      if (key) W.checkStt(); else render();
    },
    checkStt: () => send('check_stt'),
    // Opens a group, and picks it when it is ready to use.
    openAi: (group) => {
      const opened = aiOpen() !== group;
      ui.aiOpen = opened ? group : '';
      const kind = group === 'key' ? aiKeyKind() : group === 'local' ? aiLocalKind() : group;
      if (opened && aiState(kind) === 'ready') W.useAi(kind); else render();
    },
    useAi: (kind) => {
      if (kind === aiPicked()) return render();
      if (kind === 'LocalLlamaCpp') return W.usePlugin(offlineModels().find((p) => p.installed).id);
      patchConfig({ ai_provider: kind, ai_model: S.ai_providers.find((p) => p.id === kind).default_model, ...(S.config.onboarding_completed ? {} : { auto_name_meetings: true }) });
      loadAiModels();
      W.checkAi();
      render();
    },
    dropAi: () => { ui.aiOpen = ''; patchConfig({ auto_name_meetings: false }); render(); },
    setAiKey: (kind) => { ui.aiKey = kind; if (aiState(kind) === 'ready') W.useAi(kind); else render(); },
    saveAiKey: (value) => {
      const kind = aiKeyKind();
      patchConfig({ [AI_KEYS[kind]]: value.trim() });
      if (aiState(kind) !== 'ready') return render();
      if (kind !== aiPicked()) return W.useAi(kind);
      loadAiModels(true);
      W.checkAi();
    },
    setAiLocal: (kind) => { ui.aiLocal = kind; if (aiState(kind) === 'ready') W.useAi(kind); else render(); },
    saveAiUrl: (field, value) => { patchConfig({ [field]: value.trim() }); send('rescan_providers'); if (aiInUse()) loadAiModels(true); render(); },
    openKeyPage: (kind) => send('open_key_page', { kind }),
    connectAi: (kind, terminal = false) => send('connect_ai', { kind, terminal }),
    cancelConnect: () => send('cancel_connect'),
    fixSignIn: () => { ui.aiOpen = null; W.openSettingsTab('ai'); W.connectAi(S.config.ai_provider); },
    setAiModel: (ai_model) => { patchConfig({ ai_model }); W.checkAi(); },
    checkAi: () => send('check_ai'),
    finishOnboarding: () => { ui.guide = false; patchConfig({ onboarding_completed: true, ai_apps_offered: S.config.ai_apps_offered || S.ai_apps.length > 0, ui_language: uiLang() }); render(); },
    setSearch: (v) => { ui.search = v; render(); },
    toggleShowKeys: () => { ui.showKeys = !ui.showKeys; render(); },
    toggleRawTs: () => { ui.rawTimestamps = !ui.rawTimestamps; render(); },
    saveTitle: (title) => {
      const m = getActiveMeeting(); if (m) m.title = title;
      clearTimeout(noteSaveTimer);
      noteSaveTimer = setTimeout(() => send('update_meeting', { id: m?.id, title }), 250);
    },
    saveNotes: (notes_markdown) => {
      const m = getActiveMeeting(); if (m) m.notes_markdown = notes_markdown;
      clearTimeout(noteSaveTimer);
      noteSaveTimer = setTimeout(() => send('update_meeting', { id: m?.id, notes_markdown }), 300);
    },
    saveSummary: (ai_summary) => {
      ui.editSummary = true;
      const m = getActiveMeeting(); if (m) m.ai_summary = ai_summary;
      clearTimeout(noteSaveTimer);
      noteSaveTimer = setTimeout(() => send('update_meeting', { id: m?.id, ai_summary }), 300);
    },
    toggleEditSummary: () => {
      ui.editSummary = !ui.editSummary;
      if (ui.editSummary) { render(); document.getElementById('aiSumBox')?.focus(); return; }
      clearTimeout(noteSaveTimer);
      const m = getActiveMeeting();
      send('update_meeting', { id: m.id, ai_summary: m.ai_summary });
      send('get_state'); // brings back the formatted text
    },
    nameMeeting: () => send('name_meeting'),
    renameSpeaker: (sid, current) => {
      const next = prompt(t(`Rename speaker "${current}" across this meeting:`), current);
      if (next && next.trim()) send('rename_speaker', { speaker_id: sid, name: next.trim() });
    },
    setVoiceMemory: (on) => {
      if (!on) { patchConfig({ voice_memory: false }); return send('remove_plugin', { id: 'voiceprint-model' }); }
      if (!confirm(t('A voiceprint identifies a person, so the law treats it as sensitive data. Only remember the voice of people who have agreed. Turn on voice memory?'))) return render();
      patchConfig({ voice_memory: true });
      send('download_plugin', { id: 'voiceprint-model' });
    },
    rememberVoice: (sid) => send('remember_voice', { speaker_id: sid }),
    answerVoice: (sid, yes) => send('answer_voice', { speaker_id: sid, yes }),
    forgetVoice: (id, name) => {
      if (confirm(t(id ? `Forget the voice of ${name}?` : 'Forget every voice?'))) send('forget_voice', { id });
    },
    patchCfg: (changes) => patchConfig(changes),
    setSttProvider: (provider) => {
      const info = S.stt_providers.find((p) => p.id === provider);
      patchConfig({ provider, model: info?.default_model || '' });
    },
    setTpl: (tpl) => patchConfig({ default_summary_template: tpl }),
    pickAiModel: (el) => {
      const id = el.value === '?' ? prompt(t('Model ID'), S.config.ai_model) : el.value;
      if (id !== null) patchConfig({ ai_model: id.trim() });
      render();
    },
    setAiFind: (v) => { ui.aiFind = v; render(); },
    reloadAiModels: () => { loadAiModels(true); render(); },
    rescanProviders: () => send('rescan_providers'),
    refreshDevices: () => send('refresh_devices'),
    genSummary: () => { ui.editSummary = false; send('generate_summary'); },
    setAskInput: (v) => { ui.askInput = v; },
    askAi: () => {
      const question = ui.askInput.trim();
      if (!question || S.ai_busy) return;
      send('ask_ai', { question, meetings: ui.askMeetings });
      ui.askInput = ''; ui.askPick = false;
      render();
    },
    askIdea: (question) => send('ask_ai', { question, meetings: ui.askMeetings }),
    askAgain: () => { const e = S.chat.at(-1); send('ask_ai', { question: e.question, meetings: e.attached }); },
    askAbout: (id) => { ui.askMeetings = [id]; W.setView('ask'); document.getElementById('askInput')?.focus(); },
    toggleAskPick: () => { ui.askPick = !ui.askPick; ui.askFind = ''; render(); document.getElementById(ui.askPick ? 'askFind' : 'askInput')?.focus(); },
    setAskFind: (v) => { ui.askFind = v; render(); },
    attachMeeting: (id) => {
      ui.askMeetings = ui.askMeetings.includes(id) ? ui.askMeetings.filter((x) => x !== id) : [...ui.askMeetings, id];
      render();
    },
    copyAnswer: (el) => W.copyText(el.closest('.ask-turn').querySelector('.md').innerText),
    newChat: () => { ui.askMeetings = []; send('clear_chat'); },
    dlPlugin: (id) => send('download_plugin', { id }),
    removePlugin: (id) => send('remove_plugin', { id }),
    usePlugin: (id) => send('use_plugin', { id }),
    setMemSearch: (v) => { ui.memSearch = v; render(); },
    toggleMemSection: (id) => { ui.memShut[id] = !ui.memShut[id]; render(); },
    moreMem: (id) => { ui.memMore[id] = (ui.memMore[id] || 0) + 50; render(); },
    openTopic: (name) => { ui.memOpen = ui.memOpen === name ? '' : name; ui.memEdit = null; render(); },
    toggleMemNew: () => { ui.memNew = ui.memNew ? null : { kind: 'Fact', subject: '', content: '' }; render(); document.getElementById('memSubj')?.focus(); },
    setMemNew: (field, v) => { ui.memNew[field] = v; },
    addMemory: () => {
      const { kind, subject, content } = ui.memNew;
      const missing = !subject.trim() ? 'memSubj' : !content.trim() ? 'memContent' : '';
      if (missing) return document.getElementById(missing).focus();
      ui.memNew = null;
      send('add_memory', { kind, subject, content });
    },
    editMem: (id) => {
      const e = id && ui.mem.topics.flatMap((topic) => topic.entries).find((x) => x.id === id);
      ui.memEdit = e ? { id, text: e.content } : null;
      render();
      document.getElementById('memEditBox')?.focus();
    },
    setMemEdit: (v) => { ui.memEdit.text = v; },
    saveMemEdit: () => { const { id, text } = ui.memEdit; ui.memEdit = null; send('edit_memory', { id, content: text }); },
    renameTopic: (name) => { ui.memName = name ? { from: name, to: name } : null; render(); document.getElementById('memNameBox')?.select(); },
    setMemName: (v) => { ui.memName.to = v; },
    saveMemName: () => { const names = ui.memName; ui.memName = null; send('rename_topic', names); },
    forgetTopic: (name) => send('forget_topic', { name }),
    clearDoneTasks: () => send('clear_done_tasks'),
    undoMemory: () => send('undo_memory'),
    setMemAsk: (v) => { ui.memAsk = v; },
    changeMemory: () => { if (!S.ai_busy && ui.memAsk.trim()) send('change_memory', { request: ui.memAsk }); },
    toggleMemDone: (id) => send('toggle_memory_done', { id }),
    delMem: (id) => send('delete_memory', { id }),
    setCalMode: (m) => { ui.calMode = m; render(); },
    toggleCalSetup: () => { ui.calSetup = !ui.calSetup; render(); },
    calToday: () => { ui.calAnchor = new Date(); render(); },
    calShift: (dir) => {
      const d = new Date(ui.calAnchor);
      if (ui.calMode === 'month') d.setMonth(d.getMonth() + dir);
      else d.setDate(d.getDate() + dir * 7);
      ui.calAnchor = d; render();
    },
    toggleCalRange: () => { ui.calRangeOn = !ui.calRangeOn; render(); },
    setCalStart: (v) => { ui.calStart = v; render(); },
    setCalEnd: (v) => { ui.calEnd = v; render(); },
    syncIcs: () => send('sync_ics', { url: document.getElementById('icsUrlInput')?.value || '' }),
    loadIcsFile: () => send('load_ics_file'),
    startScheduled: (idx) => {
      const ev = S.scheduled_events?.[idx];
      if (!ev) return;
      const notes = ev.attendees?.length ? `Attendees: ${ev.attendees.join(', ')}\n\n` : '';
      ui.view = 'meetings'; ui.tab = 'document';
      send('new_meeting', { title: ev.title, notes });
    },
    seedSample: () => send('seed_sample_week'),
    runBench: () => send('run_benchmark'),
  };

  send('get_state');
})();
