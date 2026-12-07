(() => {
  'use strict';
  const stage = document.getElementById('stage');
  const controls = document.getElementById('demoControls');
  const scene = document.getElementById('demoBackground');
  const ctx = scene.getContext('2d');
  const listeners = new Map();
  let visible = true, running = true, phase = 0.24, revision = 0, frame = null;
  const params = new URLSearchParams(location.search);
  let locale = params.get('lang') === 'en' ? 'en' : 'zh-CN';
  // embed=1: the homepage hero. No demo buttons, and a backdrop in the page's own black so the iframe has no visible edge.
  const embed = params.get('embed') === '1';
  document.documentElement.classList.toggle('embed', embed);
  let config, autostart, nextAccount, reopen = null;
  const sleep = (ms) => new Promise(resolve => setTimeout(resolve, ms));
  const fire = (event, payload) => {
    for (const cb of listeners.get(event) ?? []) cb({ payload });
  };

  function resetData() {
    const now = Date.now();
    const names = ['studio', 'workbench', 'research', 'drafts', 'archive', 'editor'];
    config = {
      active_id: 'demo-1',
      settings: { restart_on_switch: true, auto_refresh_on_chat: true, antigravity_exe: null, panel_hotkey: 'Alt+A', panel_pinned: false },
      accounts: names.map((name, index) => ({
        id: 'demo-' + (index + 1), email: name + '@example.test', bound: true,
        quota: {
          five_pct: [72, 42, 88, 31, 64, 95][index],
          week_pct: [61, 76, 94, 55, 32, 90][index],
          five_reset_at: new Date(now + (173 - index * 13) * 60000).toISOString(),
          week_reset_at: new Date(now + (129 - index * 17) * 3600000).toISOString(),
        },
      })),
    };
    nextAccount = names.length + 1;
    autostart = false;
  }
  const snapshot = () => ({
    config: structuredClone(config), language: locale, autostart_enabled: autostart,
  });
  function paint() {
    scene.width = innerWidth;
    scene.height = innerHeight;
    const w = scene.width, h = scene.height;
    if (embed) {
      // Page black, with one light centred on the panel (symmetric left/right) that fades out well before the edges.
      ctx.fillStyle = '#0b0b0d';
      ctx.fillRect(0, 0, w, h);
      const box = stage.getBoundingClientRect();
      const x = box.left + box.width / 2, y = box.top + box.height / 2;
      const r = Math.min(w * 0.5, h * 0.5, 330);
      const glow = ctx.createRadialGradient(x, y, 0, x, y, r);
      glow.addColorStop(0, 'rgba(120,128,200,.55)');
      glow.addColorStop(.45, 'rgba(91,110,190,.24)');
      glow.addColorStop(1, 'rgba(91,140,255,0)');
      ctx.fillStyle = glow;
      ctx.fillRect(0, 0, w, h);
      frame = null;
      return;
    }
    const gradient = ctx.createLinearGradient(0, 0, w, h);
    gradient.addColorStop(0, '#191b25');
    gradient.addColorStop(0.57, '#2e2f3b');
    gradient.addColorStop(1, '#18171e');
    ctx.fillStyle = gradient;
    ctx.fillRect(0, 0, w, h);
    const x = w / 2 + (phase - 0.5) * Math.min(600, w * 0.6);
    const y = h * 0.48;
    const glow = ctx.createRadialGradient(x, y, 0, x, y, Math.min(380, Math.max(220, w * 0.4)));
    glow.addColorStop(0, 'rgba(174,141,180,.52)');
    glow.addColorStop(.57, 'rgba(114,122,172,.32)');
    glow.addColorStop(1, 'rgba(110,120,170,0)');
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, w, h);
    if (w > 500) {
      ctx.beginPath();
      ctx.roundRect(w / 2 - 260, h / 2 - 168, 360, 290, 18);
      ctx.fillStyle = 'rgba(13,14,18,.35)';
      ctx.fill();
      ctx.strokeStyle = 'rgba(222,209,235,.13)';
      ctx.stroke();
      for (let line = 0; line < 7; line++) {
        ctx.fillStyle = line === 0 ? 'rgba(221,216,234,.20)' : 'rgba(221,216,234,.08)';
        ctx.fillRect(w / 2 - 236, h / 2 - 130 + line * 24, 96 + (line * 37) % 155, 2);
      }
    }
    frame = null;
  }
  function capture(includeToast = false) {
    const rect = stage.getBoundingClientRect();
    const cut = includeToast ? 0 : 58;
    const key = [rect.left, rect.top, rect.width, rect.height, cut].join(':');
    if (frame?.key === key) return frame.value;
    const shot = document.createElement('canvas');
    shot.width = Math.round(rect.width);
    shot.height = Math.round(rect.height - cut);
    shot.getContext('2d').drawImage(scene, rect.left, rect.top + cut, rect.width, rect.height - cut,
      0, 0, shot.width, shot.height);
    const value = { data_url: shot.toDataURL(), phys_height: shot.height, scale_factor: 1,
      revision: ++revision, includes_toast: includeToast };
    frame = { key, value };
    return value;
  }
  function applyHeight(minHeight) {
    const count = Math.min(3, Math.max(1, config.accounts.length));
    const normal = 90 + 84 * count + 8 * (count - 1);
    stage.style.setProperty('--demo-height', (58 + Math.max(normal, minHeight ?? 0)) + 'px');
    // In the hero the light follows the panel's centre, so repaint when the panel changes height.
    if (embed && config) { paint(); if (visible) fire('backdrop-updated', capture(false)); }
  }
  function setVisible(next) {
    visible = next;
    stage.classList.toggle('demo-hidden', !visible);
    if (reopen) reopen.hidden = visible;
    if (visible) fire('backdrop-updated', capture(false));
    fire('panel-visibility', visible);
  }
  function setRunning(next) {
    running = Boolean(next);
    document.getElementById('demoRunning').textContent = locale === 'en'
      ? (running ? 'Simulate AGY exit' : 'Simulate AGY launch')
      : (running ? '模拟 AGY 退出' : '模拟 AGY 启动');
  }
  function labelControls() {
    for (const button of controls.querySelectorAll('[data-en]')) {
      button.textContent = locale === 'en' ? button.dataset.en : button.dataset.zh;
    }
    setRunning(running);
    if (reopen) {
      const key = config.settings.panel_hotkey || 'Alt+A';
      reopen.textContent = locale === 'en' ? `Panel closed · click or press ${key}` : `面板已收起 · 点击或按 ${key} 打开`;
    }
  }
  async function invoke(cmd, args = {}) {
    switch (cmd) {
      case 'get_state': return snapshot();
      case 'get_antigravity_running': return running;
      case 'get_backdrop': return capture(false);
      case 'refresh_backdrop': {
        const value = capture(Boolean(args.includeToast));
        return visible && args.appliedRevision !== value.revision ? value : null;
      }
      case 'set_min_panel_height': applyHeight(args.minHeight); break;
      case 'switch_account':
        await sleep(430);
        config.active_id = args.slotId;
        if (config.settings.restart_on_switch) setRunning(true);
        return snapshot();
      case 'launch_active_account': await sleep(370); setRunning(true); return snapshot();
      case 'focus_antigravity': return running;
      case 'capture_account': {
        await sleep(400);
        const id = 'demo-' + nextAccount++;
        config.accounts.push({ id, email:'captured-' + id + '@example.test', bound:true, quota:{five_pct:100,week_pct:100} });
        config.active_id = id;
        return snapshot();
      }
      case 'remove_account':
        config.accounts = config.accounts.filter(a => a.id !== args.slotId);
        if (config.active_id === args.slotId) config.active_id = config.accounts[0]?.id ?? '';
        return snapshot();
      case 'set_account_color': {
        const account = config.accounts.find(a => a.id === args.slotId);
        if (!account) throw Error('Unknown demo account');
        account.color = args.color;
        return snapshot();
      }
      case 'refresh_cli_quota': {
        await sleep(420);
        const active = config.accounts.find(a => a.id === config.active_id) ?? config.accounts[0];
        if (active) {
          active.quota = {
            ...active.quota,
            five_pct: 76,
            week_pct: 83,
            updated_at: new Date().toISOString(),
            source: 'cli_usage',
          };
        }
        return {
          state: snapshot(),
          email: active?.email ?? '',
          matched_account: Boolean(active),
          five_pct: 76,
          week_pct: 83,
        };
      }
      case 'set_restart_on_switch': config.settings.restart_on_switch = args.enabled; return snapshot();
      case 'set_auto_refresh_on_chat': config.settings.auto_refresh_on_chat = args.enabled; return snapshot();
      case 'set_autostart': autostart = args.enabled; return snapshot();
      case 'set_app_language':
        locale = args.language === 'en' ? 'en' : 'zh-CN';
        labelControls();
        return snapshot();
      case 'set_panel_pinned': config.settings.panel_pinned = args.enabled; break;
      case 'set_panel_hotkey': config.settings.panel_hotkey = args.shortcut; return args.shortcut;
      case 'get_update_info':
      case 'check_update': return { current: '0.1.4', status: 'current' };
      case 'update_settings':
        config.settings.antigravity_exe = args.antigravityExe;
        return snapshot();
      case 'sign_out_and_relogin': await sleep(370); setRunning(false); return snapshot();
      case 'hide_panel':
      case 'quit_app': setVisible(false); break;
      case 'create_shortcut': break; // No filesystem changes in the demo.
    }
    return null;
  }
  resetData();
  labelControls();
  applyHeight();
  paint();
  window.__TAURI__ = {
    core: { invoke },
    window: { getCurrentWindow: () => ({ isVisible: async () => visible }) },
    event: { listen: async (event, cb) => {
      if (!listeners.has(event)) listeners.set(event, new Set());
      listeners.get(event).add(cb);
      return () => listeners.get(event)?.delete(cb);
    }},
  };
  window.antigravityDemo = {
    open: () => setVisible(true), close: () => setVisible(false),
    setRunning,
    setBackdropPhase(value) {
      phase = Math.max(0, Math.min(1, Number(value) || 0));
      paint();
      if (visible) fire('backdrop-updated', capture(!document.getElementById('toast').hidden));
    },
    reset() {
      resetData(); setRunning(true); phase = 0.24; paint(); applyHeight();
      if (!visible) setVisible(true);
      else fire('backdrop-updated', capture(false));
      fire('state-changed');
    },
  };
  controls.hidden = embed || params.get('clean') === '1';
  if (embed) {
    // Without the demo buttons, closing the panel (Esc) needs a way back: a button, or the panel's own hotkey.
    reopen = document.createElement('button');
    reopen.type = 'button';
    reopen.className = 'demo-reopen';
    reopen.hidden = true;
    reopen.onclick = window.antigravityDemo.open;
    document.body.append(reopen);
    labelControls();
    addEventListener('keydown', (e) => {
      const hotkey = String(config.settings.panel_hotkey || 'Alt+A').split('+');
      const key = hotkey.pop().toLowerCase();
      if (!visible && e.altKey === hotkey.includes('Alt') && e.ctrlKey === hotkey.includes('Ctrl')
          && e.shiftKey === hotkey.includes('Shift') && e.key.toLowerCase() === key) {
        e.preventDefault();
        window.antigravityDemo.open();
      }
    });
  }
  document.getElementById('demoOpen').onclick = window.antigravityDemo.open;
  document.getElementById('demoRunning').onclick = () => setRunning(!running);
  document.getElementById('demoShift').onclick = () => window.antigravityDemo.setBackdropPhase(phase > 0.5 ? 0.12 : 0.88);
  document.getElementById('demoReset').onclick = window.antigravityDemo.reset;
  addEventListener('resize', paint);
})();
