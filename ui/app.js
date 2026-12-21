// Waffle v0.5 — Modern Glass WebView2 UI Controller (Zero External Dependencies)
(() => {
  const send = (cmd, payload = {}) => {
    if (window.ipc) window.ipc.postMessage(JSON.stringify({ cmd, payload }));
  };

  let S = null;
  let ui = {
    view: 'meetings', // meetings | calendar | memory | plugins | settings | benchmarks
    tab: 'document',  // document | ai | raw | telemetry
    settingsTab: 'ai', // ai | speech | audio
    search: '',
    rawTimestamps: true,
    showKeys: false,
    calMode: 'workweek', // workweek | week | month
    calAnchor: new Date(),
    calRangeOn: false,
    calStart: '',
    calEnd: '',
    askAll: false,
    askInput: '',
    orSearch: '',
    memSearch: '',
    memKind: 'Fact',
    memSubj: '',
    memContent: '',
    obStep: 0,      // 0 = Look & Name, 1 = Transcription, 2 = AI & Startup
    obSttChoice: 'offline', // offline | cloud
  };

  // Rolling 28-bar waveform state (updated at 20Hz by Rust audio engine)
  const BARS = 28;
  const micWave = new Array(BARS).fill(0);
  const sysWave = new Array(BARS).fill(0);
  let liveElapsedMs = 0;

  // Crisp inline SVG Waffle mascot (harmonious Golden Honey + Sage contrast + Spiced Berry)
  const WAFFLE_LOGO = (sz = 22) => `<svg viewBox="0 0 128 128" width="${sz}" height="${sz}" style="flex-shrink:0"><defs><linearGradient id="wg" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#F6C667"/><stop offset="55%" stop-color="#E09F3E"/><stop offset="100%" stop-color="#B86E22"/></linearGradient></defs><path d="M22 66 C22 26,106 26,106 66" fill="none" stroke="var(--matcha)" stroke-width="8.5" stroke-linecap="round"/><rect x="12" y="53" width="14" height="31" rx="7" fill="var(--matcha)"/><rect x="102" y="53" width="14" height="31" rx="7" fill="var(--matcha)"/><rect x="26" y="34" width="76" height="76" rx="19" fill="url(#wg)" stroke="#8A4D16" stroke-width="3.5"/><circle cx="51" cy="64" r="10" fill="#FAF5EE" stroke="#18130F" stroke-width="2.5"/><circle cx="53.5" cy="63" r="4.2" fill="#18130F"/><circle cx="77" cy="62" r="12" fill="#FAF5EE" stroke="#18130F" stroke-width="2.5"/><circle cx="75" cy="61" r="4.8" fill="#18130F"/><path d="M54 85 Q64 94 76 83" fill="none" stroke="#18130F" stroke-width="3.2" stroke-linecap="round"/><circle cx="82" cy="95" r="5.5" fill="var(--berry)" stroke="#18130F" stroke-width="2"/></svg>`;

  const IC = {
    doc: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/></svg>`,
    cal: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="18" rx="2"/><line x1="16" y1="2" x2="16" y2="6"/><line x1="8" y1="2" x2="8" y2="6"/><line x1="3" y1="10" x2="21" y2="10"/></svg>`,
    brain: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5a3 3 0 1 0-5.997.125 4 4 0 0 0-2.526 5.77 4 4 0 0 0 .556 6.588A4 4 0 1 0 12 18Z"/><path d="M12 5a3 3 0 1 1 5.997.125 4 4 0 0 1 2.526 5.77 4 4 0 0 1-.556 6.588A4 4 0 1 1 12 18Z"/></svg>`,
    plug: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/></svg>`,
    sliders: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/></svg>`,
    chart: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><line x1="18" y1="20" x2="18" y2="10"/><line x1="12" y1="20" x2="12" y2="4"/><line x1="6" y1="20" x2="6" y2="14"/></svg>`,
    search: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>`,
    sun: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>`,
    moon: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>`,
    popout: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><rect x="3" y="3" width="18" height="18" rx="3"/><rect x="11" y="12" width="7" height="6" rx="1.5" fill="currentColor"/></svg>`,
    expand: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/></svg>`,
    minus: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="5" y1="12" x2="19" y2="12"/></svg>`,
    close: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>`,
    folder: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>`,
    upload: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>`,
    sparkles: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3Z"/></svg>`,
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
  const fmtDateShort = (iso) => {
    const d = new Date(iso);
    return isNaN(d) ? '' : d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) + ', ' + d.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit', hour12: false });
  };
  const ymd = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  const startOfWeek = (d) => {
    const c = new Date(d.getFullYear(), d.getMonth(), d.getDate());
    const day = (c.getDay() + 6) % 7; // Mon=0
    c.setDate(c.getDate() - day);
    return c;
  };

  const toast = (msg) => {
    const el = document.getElementById('toast');
    if (!el) return;
    el.textContent = msg;
    el.classList.remove('hidden');
    clearTimeout(toast._t);
    toast._t = setTimeout(() => el.classList.add('hidden'), 2400);
  };

  const speakerColors = (sid) => {
    if (sid === 'you') return ['var(--matcha-soft)', 'var(--matcha)'];
    const p = [['var(--amber-soft)', 'var(--amber)'], ['var(--indigo-soft)', 'var(--indigo)'], ['var(--berry-soft)', 'var(--berry)']];
    let h = 0; for (let i = 0; i < sid.length; i++) h = (h * 31 + sid.charCodeAt(i)) >>> 0;
    return p[h % p.length];
  };

  const initials = (name) => (name || '?').split(/\s+/).slice(0, 2).map((w) => w[0] || '').join('').toUpperCase() || '?';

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

    const cs = getComputedStyle(document.body);
    const colBase = cs.getPropertyValue('--base-2').trim() || '#E09F3E';
    const colContrast = cs.getPropertyValue('--matcha').trim() || '#46A88C';
    const colIdle = cs.getPropertyValue('--border-strong').trim() || 'rgba(128,128,128,0.28)';

    const bars = S.window_mode === 'mini' ? 16 : BARS;
    const offset = BARS - bars;
    const gap = S.window_mode === 'mini' ? 2.5 : 3;
    const bw = Math.max(2.2, (rect.width - gap * (bars - 1)) / bars);
    const mid = rect.height / 2;
    const active = S.is_recording && !S.is_paused;

    for (let i = 0; i < bars; i++) {
      const mv = micWave[offset + i] || 0;
      const sv = sysWave[offset + i] || 0;
      const e = Math.max(mv, sv);
      const norm = active ? Math.min(1, Math.max(0.14, e * 10.5)) : 0.14;
      const hh = Math.max(2, norm * (rect.height * 0.45));
      const x = i * (bw + gap);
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

  window.__waffleStats = (_pct, _cost) => {
    // Non-destructive telemetry hook (never tears down DOM during recording)
  };

  window.__waffleStatus = (msg) => {
    if (S) S.status_line = msg;
    const el = document.getElementById('titlebarStatus');
    if (el) el.textContent = msg;
  };

  window.__waffleCopied = (md, _raw) => {
    navigator.clipboard?.writeText(md).then(() => toast('Copied Markdown document!'));
  };

  const resolvePalette = (p) => (['waffle', 'matcha', 'slate'].includes(p) ? p : 'waffle');

  window.__waffleState = (nextState) => {
    const activeEl = document.activeElement;
    const prevFocus = activeEl?.id;
    const prevSelStart = activeEl?.selectionStart;
    const prevVal = (prevFocus === 'notesBox' || prevFocus === 'meetingTitleInput' || prevFocus === 'aiSumBox')
      ? activeEl.value : null;
    S = nextState;
    liveElapsedMs = S.elapsed_ms || 0;
    const pal = resolvePalette(S.config.theme_palette);
    document.body.className = `mode-${S.window_mode} theme-${S.config.dark_mode ? 'dark' : 'light'} palette-${pal}`;
    render();
    drawWave();
    if (prevFocus) {
      const el = document.getElementById(prevFocus);
      if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA')) {
        if (prevVal !== null) el.value = prevVal;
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

  // ================= NANO TRANSLUCENT GLASS PILL (392×62) =================
  const renderMini = () => {
    const isRec = S.is_recording;
    const isPaused = S.is_paused;
    const srcLabel = S.config.capture_mode === 'MicAndSystem' ? 'Mic+Spk' : S.config.capture_mode === 'MicOnly' ? 'Mic' : 'Spk';

    return `
      <div class="mini-shell">
        <div class="mini-pill" data-drag title="${esc(S.status_line || 'Waffle')}">
          <div class="mini-drag" data-drag>
            ${WAFFLE_LOGO(22)}
            ${isRec
              ? `<span class="pill ${isPaused ? 'pill-amber' : 'pill-berry'}" style="padding:2px 8px" data-drag><span class="pulse-dot" style="${isPaused ? 'animation:none;background:var(--amber)' : ''}"></span><span id="liveTimer" style="font-family:var(--font-mono);font-size:11px" data-drag>${fmtTime(liveElapsedMs)}</span></span>`
              : `<span style="font-weight:650;font-size:13px;letter-spacing:-0.015em" data-drag>Waffle</span>`}
          </div>

          <div style="display:flex;align-items:center;gap:6px">
            ${!isRec
              ? `<button class="btn btn-sm btn-record" style="height:28px;padding:0 12px" onclick="W.startRec()">● Rec</button>`
              : `<button class="mini-icon-circle" onclick="W.togglePause()" title="${isPaused ? 'Resume' : 'Pause'}">${isPaused ? '▶' : '⏸'}</button>
                 <button class="btn btn-sm btn-stop" style="height:28px;padding:0 11px" onclick="W.stopRec()">■ Save</button>`}
          </div>

          <canvas id="waveCanvas" class="mini-wave"></canvas>

          <div style="display:flex;align-items:center;gap:3px">
            <button class="mini-src-chip" ${isRec ? 'disabled' : ''} onclick="W.cycleMode()" title="Audio source">${srcLabel}</button>
            <button class="icon-btn" style="width:26px;height:26px" title="Open Dashboard" onclick="W.setMode('dashboard')">${IC.expand}</button>
            <button class="icon-btn" style="width:26px;height:26px" title="Hide to Tray" onclick="W.hideTray()">${IC.minus}</button>
          </div>
        </div>
      </div>`;
  };

  // ================= DASHBOARD VIEWS =================
  const renderMeetingView = () => {
    const m = getActiveMeeting();
    if (!m) return `<div class="card" style="text-align:center;padding:48px"><button class="btn btn-primary" onclick="W.newMeeting()">+ Start New Meeting</button></div>`;
    const isRec = S.is_recording;
    const isPaused = S.is_paused;
    const bwSaved = m.stats.raw_capture_bytes > 0 ? ((1 - m.stats.compressed_upload_bytes / m.stats.raw_capture_bytes) * 100).toFixed(1) : null;
    const speakers = Object.entries(m.speakers || {});

    let bodyHtml = '';
    if (ui.tab === 'document') {
      // Coalesce consecutive turns by speaker
      const turns = [];
      for (const seg of m.segments || []) {
        const name = m.speakers?.[seg.speaker_id] || seg.speaker_id;
        const prev = turns[turns.length - 1];
        if (prev && prev.speaker_id === seg.speaker_id && seg.start_ms - prev.end_ms <= 20000) {
          prev.text += ' ' + seg.text;
          prev.end_ms = seg.end_ms;
        } else if (ui.settingsTab === 'plugins') {
      tabHtml = renderPluginsContent();
    } else {
          turns.push({ ...seg, name });
        }
      }
      const interimHtml = Object.values(S.interim || {}).map(([sid, txt]) =>
        `<div style="padding:8px 0;font-style:italic;color:var(--amber);font-size:13px">${esc(m.speakers?.[sid] || sid)} (live): ${esc(txt)}</div>`
      ).join('');

      bodyHtml = `
        <div class="card" style="padding:14px 16px">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px">
            <span class="section-micro" style="padding:0">Your Notes</span>
            <div style="display:flex;gap:6px">
              <button class="btn btn-sm" onclick="W.exportMd()">Copy Markdown</button>
              ${m.audio_file ? `<button class="btn btn-sm" onclick="W.retranscribe()" title="Re-run transcription on saved audio/mixed.wav">${IC.refresh} Re-transcribe</button>` : ''}
            </div>
          </div>
          <textarea id="notesBox" class="notes-area" placeholder="Jot quick notes while Waffle transcribes your mic + speakers..." oninput="W.saveNotes(this.value)">${esc(m.notes_markdown || '')}</textarea>
        </div>
        <div class="card" style="flex:1;padding:16px 20px">
          <div class="section-micro" style="padding:0;margin-bottom:10px">Conversation Transcript</div>
          ${turns.length === 0 && !interimHtml ? (() => {
            const c = S.config;
            const whisperEngineOk = (S.plugins || []).some((p) => p.id === 'whisper-cpp-engine' && p.installed);
            const whisperModelOk = (S.plugins || []).some((p) => p.category === 'Local Whisper Model' && p.installed);
            const hasCloudKey = Boolean((c.groq_api_key || '').trim() || (c.deepgram_api_key || '').trim() || (c.openai_api_key || '').trim());
            const sttReady = (c.provider === 'LocalWhisper' && whisperEngineOk && whisperModelOk) || (c.provider !== 'LocalWhisper' && (hasCloudKey || c.provider === 'DemoLocal'));
            const activeDls = (S.plugins || []).filter((p) => p.progress_stage != null);
            return `
              <div style="text-align:center;padding:42px 16px;color:var(--text-3)">
                ${WAFFLE_LOGO(42)}
                <div style="font-weight:650;color:var(--text);margin-top:12px;font-size:15px">Ready to record</div>
                <div style="font-size:12px;margin-top:4px">Mic + speakers · Local or BYOK</div>
                ${activeDls.length ? `<div style="max-width:380px;margin:16px auto 0;text-align:left;padding:12px 14px;border-radius:11px;background:var(--bg-subtle);border:1px solid var(--border)">
                  ${activeDls.map((p) => {
                    const pct = p.progress_total ? Math.min(100, Math.round((p.progress_bytes / p.progress_total) * 100)) : 25;
                    return `<div style="margin-bottom:6px"><div style="font-size:11.5px;color:var(--text-2)">${esc(p.name)}</div><div class="progress-track"><div class="progress-fill" style="width:${pct}%"></div></div></div>`;
                  }).join('')}
                </div>` : !sttReady ? `<div style="display:flex;gap:8px;justify-content:center;margin-top:16px">
                  <button class="btn btn-matcha" onclick="W.quickSetupWhisper()">Setup Offline Whisper</button>
                  <button class="btn" onclick="W.openSetupGuide()">Setup Guide</button>
                </div>` : ''}
              </div>`;
          })() : turns.map((t) => {
              const [bg, fg] = speakerColors(t.speaker_id);
              return `<div class="turn-row">
                <div class="avatar" style="background:${bg};color:${fg}">${esc(initials(t.name))}</div>
                <div style="flex:1;min-width:0">
                  <div class="turn-meta">
                    <span class="turn-speaker">${esc(t.name)}</span>
                    <span class="turn-time">${fmtTime(t.start_ms)}</span>
                  </div>
                  <div class="turn-text selectable">${esc(t.text)}</div>
                </div>
              </div>`;
            }).join('') + interimHtml}
        </div>`;
    } else if (ui.tab === 'ai') {
      bodyHtml = `
        <div class="card" style="display:flex;flex-wrap:wrap;gap:10px;align-items:center;justify-content:space-between">
          <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">
            <select class="select" style="width:225px" onchange="W.setTpl(this.value)">
              ${S.summary_templates.map((t) => `<option value="${t.id}" ${S.config.default_summary_template === t.id ? 'selected' : ''}>${esc(t.label)}</option>`).join('')}
            </select>
            <select class="select" style="width:255px" onchange="W.setAiProvider(this.value)">
              ${S.ai_providers.map((p) => `<option value="${p.id}" ${S.config.ai_provider === p.id ? 'selected' : ''}>[${p.category}] ${esc(p.label)}</option>`).join('')}
            </select>
          </div>
          <button class="btn btn-matcha" ${S.ai_busy ? 'disabled' : ''} onclick="W.genSummary()">${IC.sparkles} ${S.ai_busy ? 'Generating...' : 'Generate Summary'}</button>
        </div>

        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
            <span class="section-micro" style="padding:0">AI Summary ${m.ai_summary_provider ? `· ${esc(m.ai_summary_provider)}` : ''}</span>
            ${m.ai_summary ? `<button class="btn btn-sm" onclick="W.copyText(${JSON.stringify(m.ai_summary)})">Copy</button>` : ''}
          </div>
          <textarea id="aiSumBox" class="notes-area" style="min-height:170px" placeholder="Click Generate Summary to synthesize your notes, transcript, and Memory Vault via your Claude/Codex/Antigravity plan, OpenRouter, BYOK API, or local llama.cpp model." oninput="W.saveSummary(this.value)">${esc(m.ai_summary || '')}</textarea>
        </div>

        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
            <span class="section-micro" style="padding:0">Ask Waffle</span>
            <label style="display:flex;align-items:center;gap:8px;font-size:12px;color:var(--text-2);cursor:pointer" onclick="W.toggleAskAll()">
              <span>Search all meetings + Memory</span>
              <span class="switch ${ui.askAll ? 'on' : ''}"></span>
            </label>
          </div>
          <div style="display:flex;gap:8px">
            <input id="askInput" class="input" value="${esc(ui.askInput)}" placeholder="Ask anything about this meeting or across your Memory Vault..." oninput="W.setAskInput(this.value)" onkeydown="if(event.key==='Enter')W.askAi()" />
            <button class="btn btn-primary" ${S.ai_busy ? 'disabled' : ''} onclick="W.askAi()">Ask</button>
          </div>
          ${S.ask_answer ? `<div style="margin-top:12px;padding-top:12px;border-top:1px solid var(--border)">
            <div style="font-size:11px;color:var(--matcha);font-weight:600;margin-bottom:6px">${esc(S.ask_meta)}</div>
            <div class="selectable" style="white-space:pre-wrap;font-size:13.5px;line-height:1.6">${esc(S.ask_answer)}</div>
          </div>` : ''}
        </div>`;
    } else if (ui.tab === 'raw') {
      const lines = (m.segments || []).map((seg) => {
        const sp = m.speakers?.[seg.speaker_id] || seg.speaker_id;
        return ui.rawTimestamps ? `[${fmtTime(seg.start_ms)}] ${sp}: ${seg.text}` : `${sp}: ${seg.text}`;
      }).join('\n');
      bodyHtml = `
        <div class="card" style="flex:1;display:flex;flex-direction:column;gap:10px">
          <div style="display:flex;justify-content:space-between;align-items:center">
            <label style="display:flex;align-items:center;gap:8px;font-size:12.5px;cursor:pointer" onclick="W.toggleRawTs()">
              <span class="switch ${ui.rawTimestamps ? 'on' : ''}"></span><span>Include timestamps</span>
            </label>
            <div style="display:flex;gap:6px">
              <button class="btn btn-sm" onclick="W.copyText(${JSON.stringify(lines)})">Copy Raw</button>
              <button class="btn btn-sm" onclick="W.copyText(${JSON.stringify(JSON.stringify(m, null, 2))})">Copy JSON</button>
            </div>
          </div>
          <textarea readonly class="textarea selectable" style="flex:1;min-height:280px;font-family:var(--font-mono);font-size:12.5px;line-height:1.6">${esc(lines || 'No transcript lines yet.')}</textarea>
        </div>`;
    } else if (ui.settingsTab === 'plugins') {
      tabHtml = renderPluginsContent();
    } else {
      const st = m.stats;
      const silPct = (st.speech_ms_sent + st.silence_ms_gated) > 0 ? ((st.silence_ms_gated / (st.speech_ms_sent + st.silence_ms_gated)) * 100).toFixed(1) : '0.0';
      const avgLat = st.latency_samples_ms?.length ? Math.round(st.latency_samples_ms.reduce((a, b) => a + b, 0) / st.latency_samples_ms.length) : 0;
      bodyHtml = `
        <div class="grid-4">
          <div class="card"><div class="section-micro" style="padding:0">Bandwidth Saved</div><div style="font-size:22px;font-weight:700;color:var(--matcha);margin:4px 0">${bwSaved || '0.0'}%</div><div style="font-size:11.5px;color:var(--text-3)">${(st.compressed_upload_bytes / 1024).toFixed(1)} KB uploaded</div></div>
          <div class="card"><div class="section-micro" style="padding:0">Silence Gated</div><div style="font-size:22px;font-weight:700;color:var(--amber);margin:4px 0">${silPct}%</div><div style="font-size:11.5px;color:var(--text-3)">${(st.silence_ms_gated / 1000).toFixed(1)}s dropped</div></div>
          <div class="card"><div class="section-micro" style="padding:0">Meeting Cost</div><div style="font-size:22px;font-weight:700;color:var(--indigo);margin:4px 0">$${st.estimated_cost_usd.toFixed(4)}</div><div style="font-size:11.5px;color:var(--text-3)">vs $${st.naive_unoptimized_cost_usd.toFixed(4)} naive</div></div>
          <div class="card"><div class="section-micro" style="padding:0">Avg Latency</div><div style="font-size:22px;font-weight:700;margin:4px 0">${avgLat} ms</div><div style="font-size:11.5px;color:var(--text-3)">${st.echo_duplicates_dropped || 0} echoes dropped</div></div>
        </div>`;
    }

    return `
      <div class="meeting-header">
        <div style="flex:1;min-width:0">
          <input id="meetingTitleInput" class="meeting-title-input" value="${esc(m.title)}" oninput="W.saveTitle(this.value)" />
          <div style="display:flex;align-items:center;gap:8px;margin-top:4px;font-size:12px;color:var(--text-3)">
            <span>${fmtDateShort(m.created_at)}</span>
            <span>·</span><span>${fmtTime(m.duration_ms)}</span>
            <span>·</span><span>${esc(m.provider_used)} (${esc(m.model_used)})</span>
            ${bwSaved ? `<span class="pill pill-matcha">${bwSaved}% saved · $${m.stats.estimated_cost_usd.toFixed(4)}</span>` : ''}
          </div>
        </div>
        <div style="display:flex;gap:4px">
          <button class="icon-btn" title="Pop out Floating Glass Recorder" onclick="W.setMode('mini')">${IC.popout}</button>
          <button class="icon-btn" title="Import .WAV file" onclick="W.importWav()">${IC.upload}</button>
          <button class="icon-btn" title="Open meeting folder" onclick="W.openFolder()">${IC.folder}</button>
        </div>
      </div>

      <div class="card rec-bar">
        <div style="display:flex;align-items:center;gap:8px">
          ${!isRec
            ? `<button class="btn btn-record" onclick="W.startRec()">● Record</button>`
            : `<button class="btn btn-stop" onclick="W.stopRec()">■ Stop &amp; Save</button>
               <button class="btn btn-pill" onclick="W.togglePause()">${isPaused ? '▶ Play' : '⏸ Pause'}</button>
               <span id="liveTimer" style="font-family:var(--font-mono);font-size:12.5px;font-weight:600;color:var(--berry)">${fmtTime(liveElapsedMs)}</span>`}
        </div>
        <canvas id="waveCanvas" style="width:200px;height:28px"></canvas>
        <div style="display:flex;align-items:center;gap:8px">
          <select class="select" style="width:165px;padding:6px 10px;font-size:12px" ${isRec ? 'disabled' : ''} onchange="W.setCaptureMode(this.value)">
            <option value="MicAndSystem" ${S.config.capture_mode === 'MicAndSystem' ? 'selected' : ''}>Mic + Speakers</option>
            <option value="MicOnly" ${S.config.capture_mode === 'MicOnly' ? 'selected' : ''}>Mic Only</option>
            <option value="SystemOnly" ${S.config.capture_mode === 'SystemOnly' ? 'selected' : ''}>Speakers Only</option>
          </select>
        </div>
      </div>

      <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px">
        <div class="segmented">
          <button class="seg-btn ${ui.tab === 'document' ? 'active' : ''}" onclick="W.setTab('document')">Document</button>
          <button class="seg-btn ${ui.tab === 'ai' ? 'active' : ''}" onclick="W.setTab('ai')">AI Summary &amp; Ask</button>
          <button class="seg-btn ${ui.tab === 'raw' ? 'active' : ''}" onclick="W.setTab('raw')">Raw Transcript</button>
          <button class="seg-btn ${ui.tab === 'telemetry' ? 'active' : ''}" onclick="W.setTab('telemetry')">Telemetry</button>
        </div>
        <div style="display:flex;gap:6px;flex-wrap:wrap">
          ${speakers.map(([sid, name]) => {
            const [bg, fg] = speakerColors(sid);
            return `<button class="pill" style="border:none;cursor:pointer;background:${bg};color:${fg}" title="Click to rename speaker" onclick="W.renameSpeaker(${JSON.stringify(sid)},${JSON.stringify(name)})">${esc(name)}</button>`;
          }).join('')}
        </div>
      </div>

      <div class="workspace-scroll">${bodyHtml}</div>`;
  };

  // ================= CALENDAR VIEW (TEAMS STYLE) =================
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

    const meetings = (S.meetings || []).filter((m) => inRange(m.created_at));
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
        const dayMtgs = meetings.filter((m) => ymd(new Date(m.created_at)) === k);
        const daySched = sched.filter((e) => ymd(new Date(e.start)) === k);
        cells += `<div class="cal-month-cell ${inM ? '' : 'muted'}">
          <div style="font-size:11.5px;font-weight:700;color:${k === todayKey ? 'var(--amber)' : 'var(--text-2)'}">${d.getDate()}</div>
          ${dayMtgs.map((m) => `<div class="cal-month-pill" onclick="W.openMeeting('${m.id}')">${esc(m.title)}</div>`).join('')}
          ${daySched.map((e, idx) => `<div class="cal-month-pill" style="background:var(--matcha-soft);color:var(--matcha)" onclick="W.startScheduled(${idx})">${esc(e.title)}</div>`).join('')}
        </div>`;
      }
      calBody = `<div class="cal-grid-wrap">
        <div style="display:grid;grid-template-columns:repeat(7,1fr);background:var(--bg-subtle);border-bottom:1px solid var(--border);padding:8px 0;text-align:center;font-size:10.5px;font-weight:700;color:var(--text-3)">
          <span>MON</span><span>TUE</span><span>WED</span><span>THU</span><span>FRI</span><span>SAT</span><span>SUN</span>
        </div>
        <div class="cal-month-grid">${cells}</div>
      </div>`;
    } else if (ui.settingsTab === 'plugins') {
      tabHtml = renderPluginsContent();
    } else {
      const days = [];
      for (let i = 0; i < daysCount; i++) { const d = new Date(mon); d.setDate(d.getDate() + i); days.push(d); }
      const cols = `54px repeat(${daysCount}, 1fr)`;
      const startH = 7, endH = 21, hourH = 56;
      const nowMins = today.getHours() * 60 + today.getMinutes();
      const nowTop = ((nowMins - startH * 60) / 60) * hourH;

      calBody = `<div class="cal-grid-wrap">
        <div class="cal-head-row" style="grid-template-columns:${cols}">
          <div></div>
          ${days.map((d) => {
            const isT = ymd(d) === todayKey;
            return `<div class="cal-day-head ${isT ? 'today' : ''}">
              <span style="font-size:10.5px;font-weight:700;color:${isT ? 'var(--amber)' : 'var(--text-3)'}">${d.toLocaleDateString(undefined, { weekday: 'short' }).toUpperCase()}</span>
              <span class="cal-day-num">${d.getDate()}</span>
            </div>`;
          }).join('')}
        </div>
        <div class="cal-scroll">
          <div class="cal-body-grid" style="grid-template-columns:${cols};height:${(endH - startH) * hourH}px">
            <div class="cal-time-col">${Array.from({ length: endH - startH }, (_, h) => `<div class="cal-hour-lbl">${String(startH + h).padStart(2, '0')}:00</div>`).join('')}</div>
            ${days.map((d) => {
              const k = ymd(d);
              const isT = k === todayKey;
              const dMtgs = meetings.filter((m) => ymd(new Date(m.created_at)) === k);
              const dSched = sched.filter((e) => ymd(new Date(e.start)) === k);
              return `<div class="cal-day-col ${isT ? 'today' : ''}">
                ${dSched.map((ev, idx) => {
                  const st = new Date(ev.start), en = new Date(ev.end);
                  const sMin = st.getHours() * 60 + st.getMinutes();
                  const dur = Math.max(22, (en - st) / 60000);
                  const top = Math.max(2, ((sMin - startH * 60) / 60) * hourH);
                  const h = Math.max(34, (dur / 60) * hourH - 2);
                  return `<div class="cal-event ics" style="top:${top}px;height:${h}px" onclick="W.startScheduled(${idx})">
                    <div class="cal-event-title" style="color:var(--matcha)">${esc(ev.title)}</div>
                    <div class="cal-event-time">${st.toTimeString().slice(0, 5)}–${en.toTimeString().slice(0, 5)} · .ics</div>
                  </div>`;
                }).join('')}
                ${dMtgs.map((m) => {
                  const st = new Date(m.created_at);
                  const sMin = st.getHours() * 60 + st.getMinutes();
                  const dur = Math.max(22, (m.duration_ms || 900000) / 60000);
                  const en = new Date(st.getTime() + Math.max(60000, m.duration_ms || 0));
                  const top = Math.max(2, Math.min((endH - startH) * hourH - 38, ((sMin - startH * 60) / 60) * hourH));
                  const h = Math.max(38, (dur / 60) * hourH - 2);
                  const [bg, fg] = speakerColors(m.id);
                  return `<div class="cal-event" style="top:${top}px;height:${h}px;background:${bg};border-left-color:${fg}" onclick="W.openMeeting('${m.id}')">
                    <div class="cal-event-title" style="color:${fg}">${esc(m.title)}</div>
                    <div class="cal-event-time">${st.toTimeString().slice(0, 5)}–${en.toTimeString().slice(0, 5)} · ${m.segments?.length || 0} turns</div>
                  </div>`;
                }).join('')}
                ${isT && nowTop >= 0 && nowTop <= (endH - startH) * hourH ? `<div class="cal-now-line" style="top:${nowTop}px"></div>` : ''}
              </div>`;
            }).join('')}
          </div>
        </div>
      </div>`;
    }

    const label = ui.calMode === 'month'
      ? ui.calAnchor.toLocaleDateString(undefined, { month: 'long', year: 'numeric' })
      : `${mon.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })} – ${new Date(mon.getTime() + (daysCount - 1) * 86400000).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' })}`;

    return `
      <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:10px">
        <div style="display:flex;align-items:center;gap:8px">
          <h2 style="font-size:22px;letter-spacing:-0.02em">Calendar</h2>
          <button class="btn btn-sm" onclick="W.calToday()">Today</button>
          <button class="btn btn-sm" onclick="W.calShift(-1)">‹</button>
          <button class="btn btn-sm" onclick="W.calShift(1)">›</button>
          <span style="font-weight:600;font-size:14px">${esc(label)}</span>
        </div>
        <div class="segmented">
          <button class="seg-btn ${ui.calMode === 'workweek' ? 'active' : ''}" onclick="W.setCalMode('workweek')">Work Week</button>
          <button class="seg-btn ${ui.calMode === 'week' ? 'active' : ''}" onclick="W.setCalMode('week')">Week</button>
          <button class="seg-btn ${ui.calMode === 'month' ? 'active' : ''}" onclick="W.setCalMode('month')">Month</button>
        </div>
      </div>

      <div class="card" style="padding:10px 14px;display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px">
        <div style="display:flex;align-items:center;gap:8px;flex:1;min-width:260px">
          <input id="icsUrlInput" class="input" style="max-width:340px;padding:6px 10px;font-size:12px" value="${esc(S.config.ics_calendar_url || '')}" placeholder="Paste Google / Outlook / Teams .ics URL..." />
          <button class="btn btn-sm btn-primary" ${S.ics_syncing ? 'disabled' : ''} onclick="W.syncIcs()">${S.ics_syncing ? 'Syncing...' : 'Sync .ICS'}</button>
          <button class="btn btn-sm" onclick="W.loadIcsFile()">Load File</button>
        </div>
        <div style="display:flex;align-items:center;gap:8px">
          <label style="display:flex;align-items:center;gap:6px;font-size:12px;cursor:pointer" onclick="W.toggleCalRange()">
            <span class="switch ${ui.calRangeOn ? 'on' : ''}"></span><span>Date range</span>
          </label>
          ${ui.calRangeOn ? `<input type="date" class="input" style="width:126px;padding:4px 8px;font-size:11.5px" value="${ui.calStart}" onchange="W.setCalStart(this.value)" />
            <input type="date" class="input" style="width:126px;padding:4px 8px;font-size:11.5px" value="${ui.calEnd}" onchange="W.setCalEnd(this.value)" />` : ''}
          ${(S.meetings || []).length <= 1 ? `<button class="btn btn-sm" onclick="W.seedSample()">Preview Sample Week</button>` : ''}
        </div>
      </div>
      ${calBody}`;
  };

  // ================= SETTINGS VIEW (WITH FIRST-CLASS OPENROUTER & MODEL PICKER!) =================
  const renderSettingsView = () => {
    const c = S.config;
    const masked = ui.showKeys ? 'text' : 'password';
    const activeAiInfo = S.ai_providers.find((p) => p.id === c.ai_provider) || S.ai_providers[0];
    const activeSttInfo = S.stt_providers.find((p) => p.id === c.provider) || S.stt_providers[0];

    let tabHtml = '';
    if (ui.settingsTab === 'ai') {
      const q = ui.orSearch.trim().toLowerCase();
      const filteredOr = (S.openrouter_models || []).filter((m) =>
        !q || m.id.toLowerCase().includes(q) || m.name.toLowerCase().includes(q)
      ).slice(0, 60);

      tabHtml = `
        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
            <div style="font-weight:650;font-size:14px">Connected Plans &amp; Local AI</div>
            <button class="btn btn-sm" onclick="W.rescanProviders()">${IC.refresh} Rescan</button>
          </div>
          <div class="grid-3">
            ${(S.connected_providers || []).map((p) => {
              const active = c.ai_provider === p.kind;
              return `<div class="provider-card ${active ? 'active' : ''}">
                <div style="display:flex;align-items:center;gap:9px;min-width:0">
                  <span class="dot ${p.detected ? 'on' : ''}"></span>
                  <div style="min-width:0">
                    <div style="font-size:12.5px;font-weight:650;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${esc(p.label.split('(')[0].trim())}</div>
                    <div style="font-size:11px;color:var(--text-3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${p.detected ? 'Ready' : 'Offline'}</div>
                  </div>
                </div>
                <button class="btn btn-sm ${active ? 'btn-matcha' : ''}" onclick="W.setAiProvider('${p.kind}')">${active ? 'Active' : 'Use'}</button>
              </div>`;
            }).join('')}
          </div>
        </div>

        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:12px">
            <div style="font-weight:650;font-size:14px">OpenRouter &amp; Active Model</div>
            <button class="btn btn-sm" onclick="W.toggleShowKeys()">${ui.showKeys ? 'Hide Keys' : 'Reveal Keys'}</button>
          </div>

          <div class="grid-2" style="margin-bottom:12px">
            <div>
              <div class="section-micro" style="padding:0 0 5px">Active AI Provider</div>
              <select class="select" onchange="W.setAiProvider(this.value)">
                ${S.ai_providers.map((p) => `<option value="${p.id}" ${c.ai_provider === p.id ? 'selected' : ''}>[${p.category}] ${esc(p.label)}</option>`).join('')}
              </select>
            </div>
            <div>
              <div class="section-micro" style="padding:0 0 5px">Active Model</div>
              <div style="display:flex;gap:6px">
                <input id="aiModelInput" class="input" value="${esc(c.ai_model || '')}" placeholder="e.g. anthropic/claude-sonnet-4.6" onchange="W.patchCfg({ai_model:this.value})" />
                ${(activeAiInfo?.models || []).length ? `<select class="select" style="width:185px" onchange="if(this.value!==undefined)W.patchCfg({ai_model:this.value})">
                  <option value="">Presets…</option>
                  ${activeAiInfo.models.map((m) => `<option value="${esc(m)}" ${c.ai_model === m ? 'selected' : ''}>${esc(m || '(plan default)')}</option>`).join('')}
                </select>` : ''}
              </div>
            </div>
          </div>

          <div style="padding:12px 14px;border-radius:11px;background:var(--bg-subtle);border:1px solid var(--border)">
            <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;margin-bottom:8px">
              <div style="display:flex;align-items:center;gap:8px;flex:1;min-width:240px">
                <span style="font-size:12.5px;font-weight:650;white-space:nowrap">OpenRouter API Key</span>
                <input id="orKeyInput" type="${masked}" class="input" value="${esc(c.openrouter_api_key || '')}" placeholder="sk-or-v1-..." onchange="W.patchCfg({openrouter_api_key:this.value})" />
              </div>
              <div style="display:flex;gap:6px">
                <button class="btn btn-sm ${c.ai_provider === 'OpenRouterApi' ? 'btn-matcha' : 'btn-primary'}" onclick="W.setAiProvider('OpenRouterApi')">${c.ai_provider === 'OpenRouterApi' ? 'Using OpenRouter' : 'Use OpenRouter'}</button>
                <button class="btn btn-sm" ${S.openrouter_loading ? 'disabled' : ''} onclick="W.fetchOrModels()">${IC.refresh} ${S.openrouter_loading ? 'Fetching...' : 'Fetch Live Models'}</button>
              </div>
            </div>
            <input id="orSearchInput" class="input" style="font-size:12px;padding:6px 10px" value="${esc(ui.orSearch)}" placeholder="Search OpenRouter models (e.g. claude, gpt-4o, gemini, deepseek, qwen)..." oninput="W.setOrSearch(this.value)" />
            <div class="model-list">
              ${filteredOr.map((m) => `
                <div class="model-opt ${c.ai_provider === 'OpenRouterApi' && c.ai_model === m.id ? 'selected' : ''}" onclick="W.pickOrModel(${JSON.stringify(m.id)})">
                  <div><span style="font-weight:600">${esc(m.name)}</span> <span style="color:var(--text-3);font-family:var(--font-mono);font-size:11px">${esc(m.id)}</span></div>
                  <span style="font-family:var(--font-mono);font-size:11px;color:var(--matcha)">${esc(m.pricing)}</span>
                </div>`).join('')}
            </div>
          </div>
        </div>

        <div class="card">
          <div style="font-weight:650;font-size:14px;margin-bottom:6px">Memory</div>
          ${toggleRow('Inject Memory Vault', 'Include relevant past context', c.use_memory_in_ai, `W.patchCfg({use_memory_in_ai:${!c.use_memory_in_ai}})`)}
          ${toggleRow('Auto-Extract Memories', 'Save decisions & tasks automatically', c.auto_extract_memory_on_summary, `W.patchCfg({auto_extract_memory_on_summary:${!c.auto_extract_memory_on_summary}})`)}
          ${toggleRow('Share meetings folder with Plan CLI', 'Allow Claude / Antigravity to read notes', c.share_meetings_dir_with_plan_cli, `W.patchCfg({share_meetings_dir_with_plan_cli:${!c.share_meetings_dir_with_plan_cli}})`)}
        </div>`;
    } else if (ui.settingsTab === 'speech') {
      tabHtml = `
        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:12px">
            <div style="font-weight:650;font-size:14px">Transcription &amp; API Keys</div>
            <button class="btn btn-sm" onclick="W.toggleShowKeys()">${ui.showKeys ? 'Hide Keys' : 'Reveal Keys'}</button>
          </div>
          <div class="grid-3" style="margin-bottom:14px">
            <div>
              <div class="section-micro" style="padding:0 0 5px">Transcription Provider</div>
              <select class="select" onchange="W.setSttProvider(this.value)">
                ${S.stt_providers.map((p) => `<option value="${p.id}" ${c.provider === p.id ? 'selected' : ''}>${esc(p.label)}</option>`).join('')}
              </select>
            </div>
            <div>
              <div class="section-micro" style="padding:0 0 5px">STT Model</div>
              <select class="select" onchange="W.patchCfg({model:this.value})">
                ${(activeSttInfo?.models || []).map((m) => `<option value="${esc(m)}" ${c.model === m ? 'selected' : ''}>${esc(m)}</option>`).join('')}
              </select>
            </div>
            <div>
              <div class="section-micro" style="padding:0 0 5px">Language</div>
              <input class="input" value="${esc(c.language || 'en')}" placeholder="en or auto" onchange="W.patchCfg({language:this.value})" />
            </div>
          </div>

          <div class="grid-2">
            <div><div class="section-micro" style="padding:0 0 4px">Groq API Key (STT $0.04/hr + Llama LLM)</div><input type="${masked}" class="input" value="${esc(c.groq_api_key || '')}" placeholder="gsk_..." onchange="W.patchCfg({groq_api_key:this.value})" /></div>
            <div><div class="section-micro" style="padding:0 0 4px">Deepgram API Key (Live WS + Diarization)</div><input type="${masked}" class="input" value="${esc(c.deepgram_api_key || '')}" placeholder="dg_..." onchange="W.patchCfg({deepgram_api_key:this.value})" /></div>
            <div><div class="section-micro" style="padding:0 0 4px">OpenAI API Key (STT + GPT LLM)</div><input type="${masked}" class="input" value="${esc(c.openai_api_key || '')}" placeholder="sk-..." onchange="W.patchCfg({openai_api_key:this.value})" /></div>
            <div><div class="section-micro" style="padding:0 0 4px">OpenRouter API Key (300+ LLMs)</div><input type="${masked}" class="input" value="${esc(c.openrouter_api_key || '')}" placeholder="sk-or-v1-..." onchange="W.patchCfg({openrouter_api_key:this.value})" /></div>
            <div><div class="section-micro" style="padding:0 0 4px">Anthropic API Key (Claude Direct)</div><input type="${masked}" class="input" value="${esc(c.anthropic_api_key || '')}" placeholder="sk-ant-..." onchange="W.patchCfg({anthropic_api_key:this.value})" /></div>
            <div><div class="section-micro" style="padding:0 0 4px">Google Gemini API Key</div><input type="${masked}" class="input" value="${esc(c.gemini_api_key || '')}" placeholder="AIza..." onchange="W.patchCfg({gemini_api_key:this.value})" /></div>
            <div><div class="section-micro" style="padding:0 0 4px">Custom OpenAI-Compatible STT URL</div><input class="input" value="${esc(c.custom_endpoint_url || '')}" onchange="W.patchCfg({custom_endpoint_url:this.value})" /></div>
            <div><div class="section-micro" style="padding:0 0 4px">Ollama / LM Studio URLs</div><div style="display:flex;gap:6px"><input class="input" value="${esc(c.ollama_url || '')}" onchange="W.patchCfg({ollama_url:this.value})" /><input class="input" value="${esc(c.lm_studio_url || '')}" onchange="W.patchCfg({lm_studio_url:this.value})" /></div></div>
          </div>
        </div>`;
    } else if (ui.settingsTab === 'plugins') {
      tabHtml = renderPluginsContent();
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
                ? `<button class="btn btn-sm btn-matcha" ${S.update_installing ? 'disabled' : ''} onclick="W.installUpdate()">${S.update_installing ? 'Updating...' : `Update v${esc(upd.latest_version)}`}</button>`
                : `<button class="btn btn-sm" ${S.update_checking ? 'disabled' : ''} onclick="W.checkUpdates()">${IC.refresh} ${S.update_checking ? 'Checking...' : 'Check Updates'}</button>`}
            </div>
          </div>
          ${toggleRow('Launch at Windows Startup', 'Starts silently in system tray', Boolean(S.run_at_startup), `W.setRunAtStartup(${!S.run_at_startup})`)}
          <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:10px;padding-top:10px;border-top:1px solid var(--border)">
            <button class="btn btn-sm btn-primary" onclick="W.installApp()">${S.is_installed_app ? 'Repair Shortcuts' : 'Install App'}</button>
            <button class="btn btn-sm" onclick="W.openDataFolder()">${IC.folder} Data Folder</button>
            <button class="btn btn-sm" onclick="W.openSetupGuide()">Setup Guide</button>
            <button class="btn btn-sm" style="margin-left:auto;color:var(--berry)" onclick="W.quitApp()">Quit</button>
          </div>
        </div>
        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
            <div style="font-weight:650;font-size:14px">Theme &amp; Palette</div>
            <button class="btn btn-sm" onclick="W.toggleTheme()">${S.config.dark_mode ? `${IC.sun} Light` : `${IC.moon} Dark`}</button>
          </div>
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
            <div style="font-weight:650;font-size:14px">Audio Devices</div>
            <button class="btn btn-sm" onclick="W.refreshDevices()">${IC.refresh} Refresh</button>
          </div>
          <div class="grid-3">
            <div><div class="section-micro" style="padding:0 0 4px">Display Name</div><input class="input" value="${esc(c.local_user_name || 'You')}" onchange="W.patchCfg({local_user_name:this.value})" /></div>
            <div><div class="section-micro" style="padding:0 0 4px">Microphone</div>
              <select class="select" onchange="W.patchCfg({selected_mic_device:this.value||null})">
                <option value="">Default (${esc(S.devices.default_input || 'None')})</option>
                ${(S.devices.input_devices || []).map((d) => `<option value="${esc(d)}" ${c.selected_mic_device === d ? 'selected' : ''}>${esc(d)}</option>`).join('')}
              </select>
            </div>
            <div><div class="section-micro" style="padding:0 0 4px">Speakers</div>
              <select class="select" onchange="W.patchCfg({selected_system_device:this.value||null})">
                <option value="">Default (${esc(S.devices.default_output || 'None')})</option>
                ${(S.devices.output_loopback_devices || []).map((d) => `<option value="${esc(d)}" ${c.selected_system_device === d ? 'selected' : ''}>${esc(d)}</option>`).join('')}
              </select>
            </div>
          </div>
        </div>
        <div class="card">
          <div style="font-weight:650;font-size:14px;margin-bottom:6px">Automation</div>
          ${toggleRow('Auto-detect calls', 'Pop up Glass Bar on Zoom / Teams / Meet', c.auto_detect_meetings, `W.patchCfg({auto_detect_meetings:${!c.auto_detect_meetings}})`)}
          ${toggleRow('Auto-stop on call end', 'Save automatically when call ends', c.auto_stop_on_call_end, `W.patchCfg({auto_stop_on_call_end:${!c.auto_stop_on_call_end}})`)}
          ${toggleRow('Live speaker names', 'Detect active speaker from call window', c.read_speaker_names_uia, `W.patchCfg({read_speaker_names_uia:${!c.read_speaker_names_uia}})`)}
          ${toggleRow('Echo suppression', 'Remove speaker bleed duplicates', c.echo_suppression, `W.patchCfg({echo_suppression:${!c.echo_suppression}})`)}
          ${toggleRow('Minimize to tray on close', 'Keep running in background', c.minimize_to_tray_on_close, `W.patchCfg({minimize_to_tray_on_close:${!c.minimize_to_tray_on_close}})`)}
          ${toggleRow('Start in Mini Glass Bar', 'Launch compact floating popover', c.start_in_mini_popup, `W.patchCfg({start_in_mini_popup:${!c.start_in_mini_popup}})`)}
          ${toggleRow('Save local audio (.wav)', 'Enables 1-click re-transcribe', c.save_local_audio, `W.patchCfg({save_local_audio:${!c.save_local_audio}})`)}
        </div>`;
    }

    return `
      <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:10px">
        <h2 style="font-size:22px;letter-spacing:-0.02em">Settings</h2>
        <div class="segmented">
          <button class="seg-btn ${ui.settingsTab === 'ai' ? 'active' : ''}" onclick="W.setSettingsTab('ai')">Providers &amp; AI</button>
          <button class="seg-btn ${ui.settingsTab === 'speech' ? 'active' : ''}" onclick="W.setSettingsTab('speech')">Speech &amp; Keys</button>
          <button class="seg-btn ${ui.settingsTab === 'plugins' ? 'active' : ''}" onclick="W.setSettingsTab('plugins')">Plugins &amp; Models</button>
          <button class="seg-btn ${ui.settingsTab === 'audio' ? 'active' : ''}" onclick="W.setSettingsTab('audio')">App &amp; Audio</button>
        </div>
      </div>
      <div class="workspace-scroll">${tabHtml}</div>`;
  };

  const toggleRow = (title, desc, on, onclick) =>
    `<div class="toggle-row" onclick="${onclick}"><div><div>${title}</div><small>${desc}</small></div><span class="switch ${on ? 'on' : ''}"></span></div>`;

  // ================= PLUGINS TAB CONTENT (INSIDE SETTINGS) =================
  const renderPluginsContent = () => {
    const groups = ['Local Speech Runtime', 'Local Whisper Model', 'Local AI Runtime', 'Local Summary Model (GGUF)'];
    return groups.map((cat) => {
      const items = (S.plugins || []).filter((p) => p.category === cat);
      if (!items.length) return '';
      return `<div>
        <div class="section-micro" style="margin-bottom:8px">${esc(cat)}</div>
        <div style="display:flex;flex-direction:column;gap:8px">
          ${items.map((p) => {
            const downloading = p.progress_stage != null;
            const pct = p.progress_total ? Math.min(100, Math.round((p.progress_bytes / p.progress_total) * 100)) : 25;
            const isModel = p.category.includes('Model');
            return `<div class="card" style="padding:13px 16px;border-color:${p.installed ? 'var(--matcha)' : 'var(--border)'}">
              <div style="display:flex;align-items:center;justify-content:space-between;gap:12px">
                <div>
                  <div style="display:flex;align-items:center;gap:8px">
                    <span style="font-weight:650;font-size:13.5px">${esc(p.name)}</span>
                    <span style="font-size:11.5px;color:var(--text-3)">${esc(p.size_label)}</span>
                    ${p.installed ? `<span class="pill pill-matcha">Installed</span>` : ''}
                  </div>
                </div>
                <div style="display:flex;gap:6px;flex-shrink:0">
                  ${downloading ? `<span class="pill pill-amber">Downloading...</span>` : p.installed
                    ? `${isModel ? `<button class="btn btn-sm btn-matcha" onclick="W.usePlugin('${p.id}')">Use</button>` : ''}<button class="btn btn-sm" onclick="W.removePlugin('${p.id}')">Remove</button>`
                    : `<button class="btn btn-sm btn-primary" onclick="W.dlPlugin('${p.id}')">Download</button>`}
                </div>
              </div>
              ${downloading ? `<div style="margin-top:8px"><div style="font-size:11px;color:var(--text-2)">${esc(p.progress_stage)} (${(p.progress_bytes / 1048576).toFixed(1)}${p.progress_total ? ` / ${(p.progress_total / 1048576).toFixed(1)}` : ''} MB)</div><div class="progress-track"><div class="progress-fill" style="width:${pct}%"></div></div></div>` : ''}
            </div>`;
          }).join('')}
        </div>
      </div>`;
    }).join('');
  };

  // ================= MEMORY VAULT VIEW =================
  const renderMemoryView = () => {
    const q = ui.memSearch.trim().toLowerCase();
    const list = (S.memory_entries || []).filter((e) => !q || e.subject.toLowerCase().includes(q) || e.content.toLowerCase().includes(q));
    return `
      <div style="display:flex;justify-content:space-between;align-items:baseline">
        <h2 style="font-size:22px;letter-spacing:-0.02em">Memory Vault</h2>
        <span style="font-size:12px;color:var(--text-3)">${(S.memory_entries || []).length} saved</span>
      </div>
      <div class="card" style="padding:12px 14px;display:flex;gap:8px;flex-wrap:wrap">
        <select class="select" style="width:130px" onchange="W.setMemField('memKind',this.value)">
          ${['Person', 'Decision', 'ActionItem', 'Fact'].map((k) => `<option value="${k}" ${ui.memKind === k ? 'selected' : ''}>${k}</option>`).join('')}
        </select>
        <input id="memSubj" class="input" style="width:170px" value="${esc(ui.memSubj)}" placeholder="Person / Topic" oninput="W.setMemField('memSubj',this.value)" />
        <input id="memContent" class="input" style="flex:1;min-width:200px" value="${esc(ui.memContent)}" placeholder="Fact, decision, or action item to remember..." oninput="W.setMemField('memContent',this.value)" onkeydown="if(event.key==='Enter')W.addMemory()" />
        <button class="btn btn-primary" onclick="W.addMemory()">+ Add</button>
      </div>
      <input id="memSearch" class="input" value="${esc(ui.memSearch)}" placeholder="Filter memories..." oninput="W.setMemField('memSearch',this.value)" />
      <div class="workspace-scroll">
        ${list.length === 0 ? `<div class="card" style="text-align:center;color:var(--text-3);padding:36px">No memories yet — generate an AI Summary on any meeting or add one above.</div>`
          : list.map((e) => {
            const cls = e.kind === 'Person' ? 'pill-indigo' : e.kind === 'Decision' ? 'pill-amber' : e.kind === 'ActionItem' ? 'pill-berry' : 'pill-matcha';
            return `<div class="card" style="padding:10px 14px;display:flex;align-items:center;gap:10px">
              ${e.kind === 'ActionItem' ? `<input type="checkbox" ${e.completed ? 'checked' : ''} onchange="W.toggleMemDone('${e.id}')" />` : ''}
              <span class="pill ${cls}">${esc(e.kind)}</span>
              <strong style="font-size:13px">${esc(e.subject)}</strong>
              <span style="font-size:13px;color:var(--text-2);flex:1;${e.completed ? 'text-decoration:line-through;opacity:0.6' : ''}">${esc(e.content)}</span>
              <button class="icon-btn danger" onclick="W.delMem('${e.id}')">${IC.trash}</button>
            </div>`;
          }).join('')}
      </div>`;
  };

  // ================= BENCHMARKS VIEW =================
  const renderBenchmarksView = () => {
    const r = S.benchmark_report;
    return `
      <div style="display:flex;justify-content:space-between;align-items:center">
        <h2 style="font-size:22px;letter-spacing:-0.02em">Benchmarks</h2>
        <button class="btn btn-primary" onclick="W.runBench()">Run Benchmark</button>
      </div>
      <div class="workspace-scroll">
        ${!r ? `<div class="card" style="text-align:center;padding:42px"><button class="btn btn-primary" onclick="W.runBench()">Run 5-Minute Pipeline Benchmark Now</button></div>` : `
          <div class="grid-4">
            <div class="card"><div class="section-micro" style="padding:0">DSP + FLAC Speed</div><div style="font-size:22px;font-weight:700;color:var(--matcha);margin:4px 0">${Math.round(r.realtime_speed_factor)}x RT</div><div style="font-size:11.5px;color:var(--text-3)">${r.total_pipeline_wall_ms.toFixed(0)} ms CPU / 5 min</div></div>
            <div class="card"><div class="section-micro" style="padding:0">Bandwidth Saved</div><div style="font-size:22px;font-weight:700;color:var(--amber);margin:4px 0">${r.flac_bandwidth_saved_pct.toFixed(1)}%</div><div style="font-size:11.5px;color:var(--text-3)">${r.flac_total_compression_ratio.toFixed(1)}x FLAC reduction</div></div>
            <div class="card"><div class="section-micro" style="padding:0">Memory BM25 (500)</div><div style="font-size:22px;font-weight:700;color:var(--indigo);margin:4px 0">${r.memory_bm25_500_query_ms.toFixed(2)} ms</div><div style="font-size:11.5px;color:var(--text-3)">Pure-Rust local recall</div></div>
            <div class="card"><div class="section-micro" style="padding:0">Waffle RAM</div><div style="font-size:22px;font-weight:700;margin:4px 0">${Math.round(S.rss_mb || r.process_rss_mb)} MB</div><div style="font-size:11.5px;color:var(--text-3)">vs 400MB–4GB Yogurt</div></div>
          </div>
          <div class="card" style="padding:8px 0">
            <table class="table">
              <thead><tr><th>App / Setup</th><th>STT &amp; AI Options</th><th>RAM</th><th>Cost / 30 hrs/mo</th></tr></thead>
              <tbody>
                <tr><td><strong>Waffle (Groq + Connected Plans / OpenRouter)</strong></td><td>BYOK FLAC + Local Plugins + Plans + OpenRouter</td><td>~${Math.round(r.process_rss_mb)} MB</td><td><strong style="color:var(--matcha)">$0 – $${(r.groq_optimized_usd_hr * 30).toFixed(2)}/mo</strong></td></tr>
                <tr><td><strong>Waffle (Local whisper.cpp Plugin)</strong></td><td>100% Offline VAD-Gated Local Whisper</td><td>~${Math.round(r.process_rss_mb)} MB + model</td><td><strong style="color:var(--matcha)">$0.00/mo</strong></td></tr>
                <tr><td>FrigadeHQ / Yogurt (MIT)</td><td>Local whisper.cpp + llama.cpp only (Electron)</td><td>400 MB – 4+ GB</td><td>$0.00/mo (heavy CPU)</td></tr>
                <tr><td>Granola Business</td><td>Managed Cloud Only</td><td>150 – 350 MB</td><td>$14.00/mo</td></tr>
                <tr><td>Otter.ai Pro (20h cap)</td><td>Managed Cloud + Bot joins call</td><td>200 – 400 MB</td><td>$16.99/mo</td></tr>
                <tr><td>Fireflies.ai Pro</td><td>Managed Cloud + Bot joins call</td><td>150 – 250 MB</td><td>$18.00/mo</td></tr>
              </tbody>
            </table>
          </div>`}
      </div>`;
  };

  // ================= GUIDED 3-STEP FIRST-RUN WALKTHROUGH =================
  const renderOnboarding = () => {
    const c = S.config;
    const step = ui.obStep;
    const whisperOk = (S.plugins || []).some((p) => p.id === 'whisper-cpp-engine' && p.installed)
      && (S.plugins || []).some((p) => p.category === 'Local Whisper Model' && p.installed);
    const activeDls = (S.plugins || []).filter((p) => p.progress_stage != null);
    const detectedPlans = (S.connected_providers || []).filter((p) => p.detected);

    let body = '';
    if (step === 0) {
      body = `
        <div style="display:flex;align-items:center;gap:12px">
          ${WAFFLE_LOGO(38)}
          <div>
            <div style="font-size:19px;font-weight:700;letter-spacing:-0.025em">Welcome to Waffle</div>
            <div style="font-size:12.5px;color:var(--text-3)">Pick your look and name</div>
          </div>
        </div>
        <div class="palette-grid">
          ${(S.palettes || []).map((pal) => {
            const active = resolvePalette(c.theme_palette) === pal.id;
            return `<button class="palette-card ${active ? 'active' : ''}" onclick="W.patchCfg({theme_palette:'${pal.id}'})">
              <div class="swatch-strip">${pal.swatches.map((hex) => `<span class="swatch-dot" style="background:${hex}"></span>`).join('')}</div>
              <div style="font-size:12px;font-weight:650;color:var(--text)">${esc(pal.name)}</div>
            </button>`;
          }).join('')}
        </div>
        <div style="display:flex;gap:10px;align-items:center">
          <input id="obNameInput" class="input" value="${esc(c.local_user_name || 'You')}" placeholder="Your name" onchange="W.patchCfg({local_user_name:this.value})" />
          <button class="btn" onclick="W.toggleTheme()">${c.dark_mode ? `${IC.sun} Light` : `${IC.moon} Dark`}</button>
        </div>`;
    } else if (step === 1) {
      body = `
        <div>
          <div style="font-size:18px;font-weight:700;letter-spacing:-0.025em">Voice Transcription</div>
          <div style="font-size:12.5px;color:var(--text-3);margin-top:2px">Choose offline Whisper or a cloud API key</div>
        </div>
        <div style="display:flex;flex-direction:column;gap:8px">
          <div class="choice-card ${ui.obSttChoice === 'offline' ? 'active' : ''}" onclick="W.setObStt('offline')">
            <div>
              <div style="font-weight:650;font-size:13.5px">Offline Whisper</div>
              <div style="font-size:11.5px;color:var(--text-3)">Free · Private · Runs locally</div>
            </div>
            ${whisperOk
              ? `<span class="pill pill-matcha">Ready</span>`
              : activeDls.length
                ? `<span class="pill pill-amber">Downloading...</span>`
                : `<button class="btn btn-sm btn-matcha" onclick="event.stopPropagation();W.quickSetupWhisper()">Download</button>`}
          </div>
          ${activeDls.length ? `<div style="padding:8px 12px;border-radius:10px;background:var(--bg-subtle);border:1px solid var(--border)">
            ${activeDls.map((p) => {
              const pct = p.progress_total ? Math.min(100, Math.round((p.progress_bytes / p.progress_total) * 100)) : 25;
              return `<div style="font-size:11px;color:var(--text-2)">${esc(p.name)}</div><div class="progress-track"><div class="progress-fill" style="width:${pct}%"></div></div>`;
            }).join('')}
          </div>` : ''}
          <div class="choice-card ${ui.obSttChoice === 'cloud' ? 'active' : ''}" onclick="W.setObStt('cloud')">
            <div>
              <div style="font-weight:650;font-size:13.5px">Cloud API (BYOK)</div>
              <div style="font-size:11.5px;color:var(--text-3)">Groq · Deepgram · OpenAI</div>
            </div>
            <span class="pill pill-indigo">Fastest</span>
          </div>
        </div>
        ${ui.obSttChoice === 'cloud' ? `<div class="grid-2">
          <select class="select" onchange="W.setSttProvider(this.value)">
            <option value="Groq" ${c.provider === 'Groq' ? 'selected' : ''}>Groq</option>
            <option value="Deepgram" ${c.provider === 'Deepgram' ? 'selected' : ''}>Deepgram</option>
            <option value="OpenAI" ${c.provider === 'OpenAI' ? 'selected' : ''}>OpenAI</option>
          </select>
          <input id="obSttKey" type="password" class="input"
            value="${esc(c.provider === 'Deepgram' ? c.deepgram_api_key : c.provider === 'OpenAI' ? c.openai_api_key : c.groq_api_key)}"
            placeholder="Paste API key..."
            onchange="W.saveObSttKey(this.value)" />
        </div>` : ''}`;
    } else if (ui.settingsTab === 'plugins') {
      tabHtml = renderPluginsContent();
    } else {
      body = `
        <div>
          <div style="font-size:18px;font-weight:700;letter-spacing:-0.025em">AI &amp; Background Mode</div>
          <div style="font-size:12.5px;color:var(--text-3);margin-top:2px">Connect a plan or OpenRouter (optional)</div>
        </div>
        ${detectedPlans.length ? `<div style="display:flex;gap:6px;flex-wrap:wrap">
          ${detectedPlans.map((p) => {
            const on = c.ai_provider === p.kind;
            return `<button class="btn btn-sm ${on ? 'btn-matcha' : ''}" onclick="W.setAiProvider('${p.kind}')">● ${esc(p.label.split('(')[0].trim())}</button>`;
          }).join('')}
        </div>` : ''}
        <div style="display:flex;gap:8px">
          <input id="obOrKey" type="password" class="input" value="${esc(c.openrouter_api_key || '')}" placeholder="OpenRouter key (sk-or-v1-...)" onchange="W.patchCfg({openrouter_api_key:this.value,ai_provider:'OpenRouterApi'})" />
        </div>
        <div style="border-top:1px solid var(--border);padding-top:6px">
          ${toggleRow('Launch at Windows startup', 'Stay ready in system tray', Boolean(S.run_at_startup), `W.setRunAtStartup(${!S.run_at_startup})`)}
          ${toggleRow('Auto-detect calls', 'Pop up Glass Bar on meetings', c.auto_detect_meetings, `W.patchCfg({auto_detect_meetings:${!c.auto_detect_meetings}})`)}
        </div>`;
    }

    return `
      <div class="onboard-backdrop">
        <div class="onboard-modal">
          <div class="onboard-steps">
            <div class="onboard-bar ${step >= 0 ? 'done' : ''}"></div>
            <div class="onboard-bar ${step >= 1 ? 'done' : ''}"></div>
            <div class="onboard-bar ${step >= 2 ? 'done' : ''}"></div>
          </div>
          ${body}
          <div class="onboard-foot">
            ${step > 0
              ? `<button class="btn btn-sm" onclick="W.obPrev()">Back</button>`
              : `<button class="btn btn-sm ui-btn-ghost" onclick="W.finishOnboarding()">Skip</button>`}
            ${step < 2
              ? `<button class="btn btn-primary" onclick="W.obNext()">Continue</button>`
              : `<button class="btn btn-primary" onclick="W.finishOnboarding()">Start Using Waffle</button>`}
          </div>
        </div>
      </div>`;
  };

  // ================= MAIN SHELL RENDER =================
  const renderDashboard = () => {
    const q = ui.search.trim().toLowerCase();
    const filtered = (S.meetings || []).filter((m) =>
      !q || m.title.toLowerCase().includes(q) || (m.segments || []).some((s) => s.text.toLowerCase().includes(q))
    );

    const viewHtml = ui.view === 'meetings' ? renderMeetingView()
      : ui.view === 'calendar' ? renderCalendarView()
      : ui.view === 'memory' ? renderMemoryView()
      : ui.view === 'settings' ? renderSettingsView()
      : renderBenchmarksView();

    return `
      <div class="dash-shell">
        <div class="titlebar">
          <div class="titlebar-drag" data-drag ondblclick="W.toggleMax()">
            <div class="titlebar-brand" data-drag>${WAFFLE_LOGO(22)}<span data-drag>Waffle</span></div>
            <span style="color:var(--text-3)" data-drag>·</span>
            <span id="titlebarStatus" class="titlebar-status" data-drag>${esc(S.status_line)}</span>
          </div>
          <div class="titlebar-actions">
            ${S.update_info?.update_available ? `<button class="btn btn-sm btn-matcha" style="margin-right:4px" ${S.update_installing ? 'disabled' : ''} onclick="W.installUpdate()">${S.update_installing ? 'Updating...' : `Update v${esc(S.update_info.latest_version)}`}</button>` : ''}
            <button class="icon-btn" title="Pop out Floating Glass Recorder" onclick="W.setMode('mini')">${IC.popout}</button>
            <button class="icon-btn" title="Switch Light / Dark Glass" onclick="W.toggleTheme()">${S.config.dark_mode ? IC.sun : IC.moon}</button>
            <button class="icon-btn" title="Minimize" onclick="W.minimize()">${IC.minus}</button>
            <button class="icon-btn" title="Maximize" onclick="W.toggleMax()">${IC.expand}</button>
            <button class="icon-btn danger" title="Hide to System Tray" onclick="W.hideTray()">${IC.close}</button>
          </div>
        </div>

        <div class="dash-body">
          <aside class="sidebar">
            ${!S.is_recording
              ? `<button class="btn btn-record" style="width:100%;height:36px" onclick="W.recordNow()">● Record Now</button>`
              : `<button class="btn btn-stop" style="width:100%;height:36px" onclick="W.stopRec()">■ Stop &amp; Save</button>`}
            <div class="nav-group">
              <button class="nav-item ${ui.view === 'meetings' ? 'active' : ''}" onclick="W.setView('meetings')">${IC.doc}<span>Meetings</span></button>
              <button class="nav-item ${ui.view === 'calendar' ? 'active' : ''}" onclick="W.setView('calendar')">${IC.cal}<span>Calendar</span></button>
              <button class="nav-item ${ui.view === 'memory' ? 'active' : ''}" onclick="W.setView('memory')">${IC.brain}<span>Memory Vault</span>${(S.memory_entries || []).length ? `<span class="nav-badge">${S.memory_entries.length}</span>` : ''}</button>
            </div>
            <div class="search-box">
              ${IC.search}
              <input id="sidebarSearch" value="${esc(ui.search)}" placeholder="Search transcripts..." oninput="W.setSearch(this.value)" />
            </div>
            <div style="display:flex;align-items:center;justify-content:space-between;padding-right:2px">
              <div class="section-micro">Recent</div>
              <button class="icon-btn" style="width:22px;height:22px;font-size:14px" title="New blank note" onclick="W.newMeeting()">+</button>
            </div>
            <div class="meeting-list">
              ${filtered.map((m) => `
                <div class="meeting-row ${ui.view === 'meetings' && S.selected_meeting_id === m.id ? 'active' : ''}" onclick="W.openMeeting('${m.id}')">
                  <div style="min-width:0;flex:1">
                    <div class="meeting-row-title">${esc(m.title)}</div>
                    <div class="meeting-row-meta">${fmtDateShort(m.created_at)} · ${fmtTime(m.duration_ms)}</div>
                  </div>
                  <button class="meeting-del" title="Delete meeting" onclick="event.stopPropagation();W.delMeeting('${m.id}')">${IC.trash}</button>
                </div>`).join('')}
            </div>
            <div class="sidebar-footer">
              <button class="nav-item ${ui.view === 'settings' ? 'active' : ''}" onclick="W.setView('settings')">${IC.sliders}<span>Settings</span></button>
              <button class="nav-item ${ui.view === 'benchmarks' ? 'active' : ''}" onclick="W.setView('benchmarks')">${IC.chart}<span>Benchmarks</span></button>
            </div>
          </aside>

          <main class="main">
            ${S.last_error ? `<div class="error-banner"><span>${esc(S.last_error)}</span><button class="btn btn-sm" onclick="W.dismissError()">Dismiss</button></div>` : ''}
            ${viewHtml}
          </main>
        </div>
        ${!S.config.onboarding_completed ? renderOnboarding() : ''}
      </div>`;
  };

  const render = () => {
    const root = document.getElementById('app');
    if (!root || !S) return;
    root.innerHTML = S.window_mode === 'mini' ? renderMini() : renderDashboard();
  };

  // Drag handler for frameless custom titlebar & glass popover
  document.addEventListener('mousedown', (e) => {
    if (e.button === 0 && e.target.closest('[data-drag]') && !e.target.closest('button, input, select')) {
      send('drag_window');
    }
  });

  // Public UI actions exposed as `window.W`
  let noteSaveTimer = null;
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
    retranscribe: () => send('retranscribe_saved_audio'),
    openFolder: () => send('open_meeting_folder'),
    exportMd: () => send('export_markdown'),
    copyText: (txt) => navigator.clipboard?.writeText(txt).then(() => toast('Copied to clipboard!')),
    newMeeting: () => { ui.view = 'meetings'; ui.tab = 'document'; send('new_meeting'); },
    openMeeting: (id) => { ui.view = 'meetings'; send('select_meeting', { id }); },
    delMeeting: (id) => send('delete_meeting', { id }),
    setView: (v) => { ui.view = v; if (v === 'settings') send('rescan_providers'); render(); drawWave(); },
    setTab: (t) => { ui.tab = t; render(); drawWave(); },
    setSettingsTab: (t) => { ui.settingsTab = t; render(); },
    openSettingsTab: (t) => { ui.view = 'settings'; ui.settingsTab = t; send('rescan_providers'); render(); },
    checkUpdates: () => send('check_updates'),
    installUpdate: () => send('install_update'),
    setRunAtStartup: (enabled) => send('set_run_at_startup', { enabled }),
    installApp: () => send('install_app_shortcuts'),
    openDataFolder: () => send('open_data_folder'),
    quitApp: () => send('quit_app'),
    quickSetupWhisper: () => send('quick_setup_offline_whisper'),
    openSetupGuide: () => { ui.obStep = 0; patchConfig({ onboarding_completed: false }); },
    obNext: () => { ui.obStep = Math.min(2, ui.obStep + 1); render(); },
    obPrev: () => { ui.obStep = Math.max(0, ui.obStep - 1); render(); },
    setObStt: (choice) => {
      ui.obSttChoice = choice;
      if (choice === 'offline') patchConfig({ provider: 'LocalWhisper', model: 'ggml-base.en.bin' });
      else if (S.config.provider === 'LocalWhisper') patchConfig({ provider: 'Groq', model: 'whisper-large-v3-turbo' });
      render();
    },
    saveObSttKey: (val) => {
      if (S.config.provider === 'Deepgram') patchConfig({ deepgram_api_key: val });
      else if (S.config.provider === 'OpenAI') patchConfig({ openai_api_key: val });
      else patchConfig({ provider: 'Groq', groq_api_key: val });
    },
    finishOnboarding: () => { patchConfig({ onboarding_completed: true }); toast('Waffle is ready!'); },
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
      const m = getActiveMeeting(); if (m) m.ai_summary = ai_summary;
      clearTimeout(noteSaveTimer);
      noteSaveTimer = setTimeout(() => send('update_meeting', { id: m?.id, ai_summary }), 300);
    },
    renameSpeaker: (sid, current) => {
      const next = prompt(`Rename speaker "${current}" across this meeting:`, current);
      if (next && next.trim()) send('rename_speaker', { speaker_id: sid, name: next.trim() });
    },
    patchCfg: (changes) => patchConfig(changes),
    setSttProvider: (provider) => {
      const info = S.stt_providers.find((p) => p.id === provider);
      patchConfig({ provider, model: info?.default_model || '' });
    },
    setAiProvider: (ai_provider) => {
      const info = S.ai_providers.find((p) => p.id === ai_provider);
      patchConfig({ ai_provider, ai_model: info?.default_model || '' });
    },
    setTpl: (tpl) => patchConfig({ default_summary_template: tpl }),
    pickOrModel: (id) => { patchConfig({ ai_provider: 'OpenRouterApi', ai_model: id }); toast(`Selected ${id}`); },
    setOrSearch: (v) => { ui.orSearch = v; render(); },
    fetchOrModels: () => send('fetch_openrouter_models'),
    rescanProviders: () => send('rescan_providers'),
    refreshDevices: () => send('refresh_devices'),
    genSummary: () => send('generate_summary'),
    toggleAskAll: () => { ui.askAll = !ui.askAll; render(); },
    setAskInput: (v) => { ui.askInput = v; },
    askAi: () => { if (ui.askInput.trim()) send('ask_ai', { question: ui.askInput, all_meetings: ui.askAll }); },
    dlPlugin: (id) => send('download_plugin', { id }),
    removePlugin: (id) => send('remove_plugin', { id }),
    usePlugin: (id) => send('use_plugin', { id }),
    setMemField: (k, v) => { ui[k] = v; if (k === 'memSearch') render(); },
    addMemory: () => {
      if (!ui.memContent.trim()) return;
      send('add_memory', { kind: ui.memKind, subject: ui.memSubj, content: ui.memContent });
      ui.memSubj = ''; ui.memContent = '';
    },
    toggleMemDone: (id) => send('toggle_memory_done', { id }),
    delMem: (id) => send('delete_memory', { id }),
    setCalMode: (m) => { ui.calMode = m; render(); },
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
