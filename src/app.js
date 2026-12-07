import { createGlass } from './glass.js';
import { bindStaticUi, language, tr } from './i18n.js';

(() => {
  'use strict';

  const tauri = window.__TAURI__;
  const invoke = tauri?.core?.invoke
    ? (cmd, args) => tauri.core.invoke(cmd, args)
    : async () => null;
  const listen = tauri?.event?.listen
    ? (ev, cb) => tauri.event.listen(ev, cb)
    : async () => () => {};

  const MONO = {
    valOn: '#F2F2F2',
    valOff: '#8A8A8A',
    barOn: '#EDEDED',
    barOff: '#5A5A5A',
    warn: '#FFC72C',
    empty: '#FF3B2F',
    unknown: '#7A7A7A',
  };
  const OFFLINE_ORB = ['rgba(138,138,138,.46)', 'rgba(174,174,174,.42)', 'rgba(232,232,232,.48)'];
  const PROCESS_CHECK_MS = 1000;
  const PROCESS_IDLE_PINNED_MS = 2500;

  // Account pool defaults cycle in this order. An explicit color overrides just that account.
  const PALETTES = [
    {
      id: 'yellow', label: 'Yellow',
      dot: '#FFB91E',
      orbOn: ['rgba(255,165,0,.58)', 'rgba(255,212,40,.54)', 'rgba(255,244,200,.64)'],
      orbOff: ['rgba(225,160,35,.46)', 'rgba(235,200,75,.42)', 'rgba(248,236,195,.48)'],
      d1: 'rgba(255,185,30,.34)',
      d2: 'rgba(255,185,30,.12)',
    },
    {
      id: 'blue', label: 'Blue',
      dot: '#3C82FF',
      orbOn: ['rgba(45,100,255,.60)', 'rgba(70,190,255,.52)', 'rgba(215,238,255,.64)'],
      orbOff: ['rgba(75,120,225,.48)', 'rgba(90,170,235,.42)', 'rgba(210,228,248,.48)'],
      d1: 'rgba(60,130,255,.34)',
      d2: 'rgba(60,130,255,.12)',
    },
    {
      id: 'green', label: 'Green',
      dot: '#28CD73',
      orbOn: ['rgba(20,190,105,.58)', 'rgba(120,235,140,.50)', 'rgba(220,255,225,.64)'],
      orbOff: ['rgba(45,170,105,.46)', 'rgba(115,210,135,.40)', 'rgba(215,242,220,.48)'],
      d1: 'rgba(40,205,115,.34)',
      d2: 'rgba(40,205,115,.12)',
    },
    {
      id: 'red', label: 'Red',
      dot: '#DB7168',
      orbOn: ['rgba(214,66,56,.61)', 'rgba(223,113,103,.51)', 'rgba(244,210,205,.61)'],
      orbOff: ['rgba(166,85,79,.47)', 'rgba(182,119,111,.42)', 'rgba(223,190,183,.46)'],
      d1: 'rgba(219,91,82,.27)',
      d2: 'rgba(219,91,82,.09)',
    },
    {
      id: 'purple', label: 'Purple',
      dot: '#A491CB',
      orbOn: ['rgba(130,102,181,.61)', 'rgba(165,142,205,.52)', 'rgba(228,216,242,.62)'],
      orbOff: ['rgba(119,100,151,.47)', 'rgba(155,137,178,.42)', 'rgba(211,199,226,.46)'],
      d1: 'rgba(158,128,205,.29)',
      d2: 'rgba(158,128,205,.10)',
    },
  ];
  const PALETTE_BY_ID = new Map(PALETTES.map((palette) => [palette.id, palette]));
  const paletteFor = (account, index) => PALETTE_BY_ID.get(account.color) ?? PALETTES[index % PALETTES.length];

  function buildWavePath(amp, base, phase) {
    let d = 'M0 ' + (base + amp * Math.sin(phase)).toFixed(2);
    for (let i = 1; i <= 88; i++) {
      const x = i / 2;
      d += ' L' + x + ' ' + (base + amp * Math.sin((2 * Math.PI * x) / 22 + phase)).toFixed(2);
    }
    return d + ' L44 22 L0 22 Z';
  }

  const waveDefs = document.querySelector('.svg-defs defs');
  [
    buildWavePath(2.4, 9.5, 0),
    buildWavePath(3.0, 12.0, 1.9),
    buildWavePath(2.0, 14.5, 3.7),
  ].forEach((d, i) => {
    const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.id = `orb-wave-${i}`;
    path.setAttribute('d', d);
    waveDefs.appendChild(path);
  });

  const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

  const state = {
    panelState: null,
    panelVisible: false,
    windowFocused: document.hasFocus(),
    pointerInside: false,
    antigravityRunning: false,
    pendingAccountId: null,
    accountMutation: false,
    menuOpen: false,
    switching: false,
    toastTimer: null,
    renderedIdsKey: '',
  };

  function isPanelEngaged() {
    return !state.panelState?.config.settings?.panel_pinned ||
      state.windowFocused ||
      state.pointerInside;
  }

  const glowsEl = document.getElementById('glows');
  const boardGlow = glowsEl.querySelector('.board-glow');
  const panelEl = document.getElementById('panel');
  const accountsEl = document.getElementById('accounts');
  const moreBtn = document.getElementById('moreBtn');
  const menuEl = document.getElementById('menu');
  const menuRefresh = document.getElementById('menuRefresh');
  const menuManage = document.getElementById('menuManage');
  const menuRestart = document.getElementById('menuRestart');
  const menuRestartVal = document.getElementById('menuRestartVal');
  const menuSettings = document.getElementById('menuSettings');
  const manageSheet = document.getElementById('manageSheet');
  const addCurrentBtn = document.getElementById('addCurrentBtn');
  const reloginBtn = document.getElementById('reloginBtn');
  const manageBody = document.getElementById('manageBody');
  const manageClose = document.getElementById('manageClose');
  const settingsSheet = document.getElementById('settingsSheet');
  const settingsClose = document.getElementById('settingsClose');
  const setAutostart = document.getElementById('setAutostart');
  const setPanelPinned = document.getElementById('setPanelPinned');
  const setAutoRefresh = document.getElementById('setAutoRefresh');
  const setHotkey = document.getElementById('setHotkey');
  const setHotkeyBtn = document.getElementById('setHotkeyBtn');
  const setExePath = document.getElementById('setExePath');
  const setSaveBtn = document.getElementById('setSaveBtn');
  const setShortcutBtn = document.getElementById('setShortcutBtn');
  const setQuitBtn = document.getElementById('setQuitBtn');
  const setLanguage = document.getElementById('setLanguage');
  const updateStatus = document.getElementById('updateStatus');
  const checkUpdateBtn = document.getElementById('checkUpdateBtn');
  const toastEl = document.getElementById('toast');
  const toastMessage = document.getElementById('toastMessage');
  const stageEl = document.getElementById('stage');

  const rowRefs = [];
  let activeGlowRow = null;
  let glowFrame = 0;
  const glass = createGlass(panelEl, toastEl);
  const applyStaticLanguage = bindStaticUi(manageSheet, settingsSheet, menuSettings);
  let activeToast = null;
  let updateInfo = null;
  let checkingUpdate = false;

  function renderUpdate() {
    const ready = updateInfo?.status === 'available';
    checkUpdateBtn.textContent = tr(checkingUpdate ? 'Checking…' : ready ? 'Update' : 'Check for updates');
    if (!updateInfo) return;
    const message = {
      available: 'Version {version} is available',
      current: 'You are up to date',
      unconfigured: 'Release repository not configured',
      unavailable: 'Unable to check right now',
      idle: 'Version {version}',
    }[updateInfo.status];
    updateStatus.textContent = tr(message || 'Version {version}', {
      version: ready ? updateInfo.version : updateInfo.current,
    });
  }

  function acceptUpdate(next) {
    if (next && (next.status !== 'idle' || !updateInfo)) {
      updateInfo = next;
      renderUpdate();
    }
  }

  function setLanguageUi(locale) {
    applyStaticLanguage(locale);
    setLanguage.value = language();
    menuSettings.lang = language();
    renderUpdate();
    renderToastCopy();
  }

  setLanguageUi(navigator.language?.startsWith('zh') ? 'zh-CN' : 'en');

  function renderToastCopy() {
    if (!activeToast) return;
    const { msg, values } = activeToast;
    const copyLocale = manageSheet.hidden && settingsSheet.hidden ? 'en' : language();
    const localized = Object.hasOwn(values, 'color')
      ? { ...values, color: tr(values.color, {}, copyLocale) } : values;
    toastEl.lang = copyLocale;
    toastMessage.textContent = tr(msg, localized, copyLocale);
  }

  function showToast(msg, duration = 2600, values = {}) {
    if (!msg) return;
    const wasHidden = toastEl.hidden;
    activeToast = { msg, values };
    renderToastCopy();
    toastEl.hidden = false;
    if (wasHidden && state.panelVisible) refreshVisibleBackdrop(visibilityRevision);
    clearTimeout(state.toastTimer);
    state.toastTimer = setTimeout(() => {
      toastEl.hidden = true;
      activeToast = null;
    }, duration);
  }

  function syncMinHeight() {
    if (!settingsSheet.hidden) {
      invoke('set_min_panel_height', { minHeight: 556 });
    } else if (!manageSheet.hidden) {
      invoke('set_min_panel_height', { minHeight: 358 });
    } else {
      invoke('set_min_panel_height', { minHeight: null });
    }
  }

  function usageValueColor(pct, isActive, running) {
    if (pct === null || pct === undefined) return MONO.unknown;
    if (running && pct < 15) return MONO.empty;
    if (running && pct < 40) return MONO.warn;
    return isActive ? MONO.valOn : MONO.valOff;
  }

  function usageBarColor(pct, isActive, running) {
    if (pct === null || pct === undefined) return MONO.barOff;
    if (running && pct < 15) return MONO.empty;
    if (running && pct < 40) return MONO.warn;
    return isActive ? MONO.barOn : MONO.barOff;
  }

  function formatFiveWindow(pct, resetAt, nowMs) {
    if (!resetAt) {
      return {
        pct,
        text: pct === null || pct === undefined ? '—' : `${pct}%`,
        reset: '—',
        nextTickMs: null,
      };
    }
    const target = Date.parse(resetAt);
    if (Number.isNaN(target)) {
      return {
        pct,
        text: pct === null || pct === undefined ? '—' : `${pct}%`,
        reset: resetAt,
        nextTickMs: null,
      };
    }
    const diffMs = target - nowMs;
    if (diffMs <= 0) {
      return { pct, text: pct == null ? '—' : `${pct}%`, reset: '—', nextTickMs: null };
    }
    const totalMin = Math.floor(diffMs / 60000);
    const hrs = Math.floor(totalMin / 60);
    const mins = totalMin % 60;
    const resetStr = totalMin <= 0 ? '<1m' : hrs > 0 ? `${hrs}h ${mins}m` : `${mins}m`;
    const nextTickMs = diffMs % 60000 + 25;
    return {
      pct,
      text: pct === null || pct === undefined ? '—' : `${pct}%`,
      reset: resetStr,
      nextTickMs,
    };
  }

  function formatWeekWindow(pct, resetAt, nowMs) {
    if (!resetAt) {
      return {
        pct,
        text: pct === null || pct === undefined ? '—' : `${pct}%`,
        reset: '—',
        title: '',
        nextTickMs: null,
      };
    }
    const target = Date.parse(resetAt);
    if (Number.isNaN(target)) {
      return {
        pct,
        text: pct === null || pct === undefined ? '—' : `${pct}%`,
        reset: resetAt,
        title: resetAt,
        nextTickMs: null,
      };
    }
    const minuteMs = 60000;
    const hourMs = 60 * minuteMs;
    const dayMs = 24 * hourMs;
    const remainingMs = target - nowMs;
    if (remainingMs <= 0) return { pct, text: pct == null ? '—' : `${pct}%`, reset: '—', title: '', nextTickMs: null };
    const hours = Math.floor(remainingMs / hourMs);
    const minutes = Math.floor((remainingMs % hourMs) / minuteMs);
    const reset = remainingMs >= dayMs
      ? `${Math.floor(hours / 24)}d ${hours % 24}h`
      : remainingMs >= minuteMs ? `${hours}h ${minutes}m` : '<1m';
    // Update just after the next displayed unit drops, or at the actual reset.
    const step = remainingMs >= dayMs ? hourMs : minuteMs;
    const nextTickMs = (remainingMs % step) + 25;
    const dt = new Date(target);
    const shortDate = `${MONTHS[dt.getMonth()]} ${dt.getDate()}`;
    const fullTime = `${shortDate}, ${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}`;
    return {
      pct,
      text: pct === null || pct === undefined ? '—' : `${pct}%`,
      reset,
      title: `Weekly quota resets ${fullTime}`,
      nextTickMs,
    };
  }

  let boundaryTimer = null;
  function clearBoundaryTimer() {
    if (boundaryTimer !== null) {
      clearTimeout(boundaryTimer);
      boundaryTimer = null;
    }
  }

  function scheduleNextBoundaryTick(delayMs) {
    clearBoundaryTimer();
    if (!state.panelVisible || delayMs === null || !Number.isFinite(delayMs)) {
      return;
    }
    const wait = Math.min(3600000, Math.max(1000, Math.ceil(delayMs)));
    boundaryTimer = setTimeout(() => {
      boundaryTimer = null;
      render();
    }, wait);
  }

  // Rebuilds card rows only when the account list membership/order actually changes
  function ensureCardsDom(accounts) {
    const key = accounts.map((a) => a.id).join('|');
    if (key === state.renderedIdsKey && (accounts.length > 0 || accountsEl.children.length > 0)) {
      return;
    }
    state.renderedIdsKey = key;
    const scrollTop = accountsEl.scrollTop;
    accountsEl.innerHTML = '';
    rowRefs.length = 0;
    accountsEl.classList.toggle('is-scrollable', accounts.length > 3);

    if (accounts.length === 0) {
      const emptyBtn = document.createElement('button');
      emptyBtn.type = 'button';
      emptyBtn.className = 'empty-card';
      emptyBtn.textContent = '+ Add current Antigravity account';
      emptyBtn.addEventListener('click', handleAddCurrentAccount);
      accountsEl.appendChild(emptyBtn);
      return;
    }

    const cards = document.createDocumentFragment();
    accounts.forEach((acc, i) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'card';
      btn.innerHTML = `
        <span class="orb" aria-hidden="true">
          <svg class="w1" width="48" height="24" viewBox="0 0 44 22"><use href="#orb-wave-0"></use></svg>
          <svg class="w2" width="48" height="24" viewBox="0 0 44 22"><use href="#orb-wave-1"></use></svg>
          <svg class="w3" width="48" height="24" viewBox="0 0 44 22"><use href="#orb-wave-2"></use></svg>
          <span class="orb-ring"></span>
        </span>
        <span class="card-content">
          <span class="email"><span class="email-text"></span></span>
          <span class="metrics">
            <span class="m-label">5H</span>
            <span class="m-track"><span class="m-fill five-fill"></span></span>
            <span class="m-val five-val">—</span>
            <span class="m-meta five-reset">—</span>
            <span class="m-label">WEEK</span>
            <span class="m-track"><span class="m-fill week-fill"></span></span>
            <span class="m-val week-val">—</span>
            <span class="m-meta week-reset">—</span>
          </span>
        </span>
      `;

      btn.addEventListener('click', () => handleAccountClick(i));
      cards.appendChild(btn);

      rowRefs.push({
        btn,
        orb: btn.querySelector('.orb'),
        paths: btn.querySelectorAll('.orb use'),
        emailText: btn.querySelector('.email-text'),
        five: metricRefs(btn, 'five', formatFiveWindow),
        week: metricRefs(btn, 'week', formatWeekWindow),
      });
    });
    accountsEl.appendChild(cards);
    accountsEl.scrollTop = scrollTop;
  }

  function syncBoardGlow() {
    if (!activeGlowRow) return;
    const top = activeGlowRow.offsetTop - accountsEl.scrollTop;
    const inView = top < accountsEl.clientHeight && top + activeGlowRow.offsetHeight > 0;
    glowsEl.classList.toggle('is-offscreen', !inView);
    if (inView) boardGlow.style.top = `${accountsEl.offsetTop + top + 25 - 150}px`;
  }

  accountsEl.addEventListener('scroll', () => {
    if (!activeGlowRow || glowFrame) return;
    glowFrame = requestAnimationFrame(() => {
      glowFrame = 0;
      syncBoardGlow();
    });
  }, { passive: true });

  function metricRefs(row, kind, format) {
    return {
      fill: row.querySelector(`.${kind}-fill`),
      value: row.querySelector(`.${kind}-val`),
      reset: row.querySelector(`.${kind}-reset`),
      format,
    };
  }

  function updateMetric(metric, pct, resetAt, now, active, running) {
    const cached = metric.clock;
    if (!cached || cached.pct !== pct || cached.resetAt !== resetAt ||
        now < cached.now || now >= cached.nextAt) {
      const view = metric.format(pct, resetAt, now);
      metric.clock = { pct, resetAt, now, view, nextAt: now + (view.nextTickMs ?? Infinity) };
    }
    const { view, nextAt } = metric.clock;
    const prev = metric.applied;
    const colorsChanged = !prev || prev.pct !== view.pct ||
      metric.active !== active || metric.running !== running;
    if (!prev || prev.pct !== view.pct) metric.fill.style.width = `${view.pct ?? 0}%`;
    if (colorsChanged) {
      metric.fill.style.background = usageBarColor(view.pct, active, running);
      metric.value.style.color = usageValueColor(view.pct, active, running);
      metric.active = active;
      metric.running = running;
    }
    if (!prev || prev.text !== view.text) metric.value.textContent = view.text;
    if (!prev || prev.reset !== view.reset) metric.reset.textContent = view.reset;
    if (!prev || prev.title !== view.title) metric.reset.title = view.title || '';
    metric.applied = view;
    return nextAt - now;
  }

  function render() {
    if (!state.panelState) return;
    const { config } = state.panelState;
    const accounts = config.accounts || [];
    const running = state.antigravityRunning;
    const visibleAccountId = running ? (state.pendingAccountId ?? config.active_id) : null;
    glowsEl.classList.toggle('is-offline', !running);
    ensureCardsDom(accounts);
    activeGlowRow = null;

    const nowMs = Date.now();
    let earliestNextTick = Infinity;
    const sheetsHidden = manageSheet.hidden && settingsSheet.hidden;
    const canAnimate = state.panelVisible && sheetsHidden && isPanelEngaged();

    for (let i = 0; i < accounts.length; i++) {
      const acc = accounts[i];
      const ref = rowRefs[i];
      const pal = paletteFor(acc, i);

      const isActive = acc.id === visibleAccountId;

      if (isActive) {
        activeGlowRow = ref.btn;
        if (boardGlow.dataset.color !== pal.id) {
          boardGlow.dataset.color = pal.id;
          boardGlow.style.background = `radial-gradient(closest-side, ${pal.d1}, ${pal.d2} 42%, transparent 100%)`;
        }
      }
      if (ref.active !== isActive) {
        ref.btn.classList.toggle('is-active', isActive);
        ref.btn.setAttribute('aria-current', String(isActive));
        ref.active = isActive;
      }
      const label = isActive ? `${acc.email}, current account`
        : !running && acc.id === config.active_id ? `Open ${acc.email}` : `Switch to ${acc.email}`;
      if (ref.label !== label) {
        ref.btn.setAttribute('aria-label', label);
        ref.label = label;
      }
      ref.orb.classList.toggle('is-running', isActive && canAnimate);
      const fills = !running ? OFFLINE_ORB : isActive ? pal.orbOn : pal.orbOff;
      if (ref.fills !== fills) {
        ref.paths.forEach((path, channel) => path.setAttribute('fill', fills[channel]));
        ref.fills = fills;
      }
      if (ref.email !== acc.email) {
        ref.emailText.textContent = acc.email;
        ref.email = acc.email;
      }

      const q = acc.quota || {};
      const quotaDate = Date.parse(q.updated_at);
      const quotaTitle = Number.isFinite(quotaDate)
        ? `Last reported quota: ${new Date(quotaDate).toLocaleString()}` : 'No confirmed quota saved';
      if (ref.btn.title !== quotaTitle) ref.btn.title = quotaTitle;
      earliestNextTick = Math.min(
        earliestNextTick,
        updateMetric(ref.five, q.five_pct, q.five_reset_at, nowMs, isActive, running),
        updateMetric(ref.week, q.week_pct, q.week_reset_at, nowMs, isActive, running),
      );
    }
    boardGlow.classList.toggle('is-active', Boolean(activeGlowRow));
    if (state.panelVisible && sheetsHidden) syncBoardGlow();

    const restartOn = Boolean(config.settings?.restart_on_switch);
    if (menuRestart.getAttribute('aria-checked') !== String(restartOn)) {
      menuRestart.setAttribute('aria-checked', String(restartOn));
    }
    const restartLabel = restartOn ? 'ON' : 'OFF';
    if (menuRestartVal.textContent !== restartLabel) menuRestartVal.textContent = restartLabel;

    scheduleNextBoundaryTick(earliestNextTick);
  }

  function setMenuOpen(open) {
    if (state.menuOpen === open) return;
    state.menuOpen = open;
    menuEl.hidden = !open;
    moreBtn.setAttribute('aria-expanded', open ? 'true' : 'false');
  }

  let panelStateRevision = 0;

  function acceptPanelState(panelState) {
    state.panelState = panelState;
    panelStateRevision++;
    if (panelState.language && panelState.language !== language()) {
      setLanguageUi(panelState.language);
      markedManageAccounts = '';
      setExePath.placeholder = panelState.default_exe || tr('Auto-detected Antigravity.exe');
    }
  }

  async function refreshState() {
    const revision = ++panelStateRevision;
    try {
      const res = await invoke('get_state');
      if (res && revision === panelStateRevision && state.panelVisible) {
        acceptPanelState(res);
        render();
        if (!manageSheet.hidden && markedManageAccounts !== manageKey(res.config.accounts)) {
          renderManageSheet();
        }
      }
    } catch (err) {
      showToast(String(err));
    }
  }

  const BACKDROP_ACTIVE_MS = 450;
  const BACKDROP_IDLE_PINNED_MS = 1600;
  let processTimer = null;
  let backdropTimer = null;
  let visibilityRevision = 0;
  let processProbeRevision = 0;
  let backdropRequest = null;

  async function probeAntigravity() {
    const revision = ++processProbeRevision;
    const visibility = visibilityRevision;
    const running = Boolean(await invoke('get_antigravity_running'));
    if (state.panelVisible && visibility === visibilityRevision &&
        revision === processProbeRevision && state.antigravityRunning !== running) {
      state.antigravityRunning = running;
      render();
    }
    return running;
  }

  async function refreshVisibleBackdrop(visibility) {
    if (!state.panelVisible || visibility !== visibilityRevision) return;
    const includeToast = !toastEl.hidden;
    if (backdropRequest) {
      backdropRequest.queued = true;
      if (includeToast && !backdropRequest.includeToast) backdropRequest.needsToast = true;
      return;
    }
    const request = { includeToast, needsToast: false, queued: false };
    backdropRequest = request;
    try {
      const cap = await invoke('refresh_backdrop', { appliedRevision: glass.revision, includeToast });
      if (state.panelVisible && visibility === visibilityRevision && cap) await glass.apply(cap);
    } catch {
      // Keep the last good backdrop if Windows can't sample behind the panel.
    } finally {
      backdropRequest = null;
      if (state.panelVisible && visibility === visibilityRevision &&
          (request.queued || (request.needsToast && !toastEl.hidden))) {
        refreshVisibleBackdrop(visibility);
      }
    }
  }

  function scheduleBackdropTick(visibility) {
    clearTimeout(backdropTimer);
    if (!state.panelVisible || visibility !== visibilityRevision) return;
    const delay = isPanelEngaged() ? BACKDROP_ACTIVE_MS : BACKDROP_IDLE_PINNED_MS;
    backdropTimer = setTimeout(async () => {
      await refreshVisibleBackdrop(visibility);
      scheduleBackdropTick(visibility);
    }, delay);
  }

  async function watchAntigravity(visibility) {
    clearTimeout(processTimer);
    if (!state.panelVisible || visibility !== visibilityRevision) return;
    // A transient IPC failure is retried on the next tick without a toast every second.
    await probeAntigravity().catch(() => {});
    if (state.panelVisible && visibility === visibilityRevision) {
      const delay = isPanelEngaged() ? PROCESS_CHECK_MS : PROCESS_IDLE_PINNED_MS;
      processTimer = setTimeout(() => watchAntigravity(visibility), delay);
    }
  }

  function setEngagement(patch) {
    const wasEngaged = isPanelEngaged();
    Object.assign(state, patch);
    const nowEngaged = isPanelEngaged();
    if (!state.panelVisible || wasEngaged === nowEngaged) return;
    render();
    if (nowEngaged) refreshVisibleBackdrop(visibilityRevision);
    scheduleBackdropTick(visibilityRevision);
  }

  function setPanelVisible(visible) {
    if (visible === state.panelVisible) return;
    state.panelVisible = visible;
    const visibility = ++visibilityRevision;
    if (visible) {
      state.windowFocused = document.hasFocus();
      render();
      refreshState();
      if (!toastEl.hidden) refreshVisibleBackdrop(visibility);
      scheduleBackdropTick(visibility);
      watchAntigravity(visibility);
    } else {
      clearTimeout(processTimer);
      clearTimeout(backdropTimer);
      state.pointerInside = false;
      state.antigravityRunning = false;
      setMenuOpen(false);
      clearBoundaryTimer();
      render();
    }
  }

  async function handleAddCurrentAccount() {
    if (state.accountMutation) return;
    state.accountMutation = true;
    try {
      showToast('Capturing current Antigravity login…', 3500);
      acceptPanelState(await invoke('capture_account'));
      render();
      if (!manageSheet.hidden) {
        renderManageSheet();
      }
      syncMinHeight();
      showToast('Desktop login saved.');
    } catch (err) {
      showToast(String(err), 4200);
    } finally {
      state.accountMutation = false;
    }
  }

  async function handleAccountClick(index) {
    if (!state.panelState || state.switching) return;
    setMenuOpen(false);
    const { config } = state.panelState;
    const acc = config.accounts[index];
    if (!acc) return;

    // Preserve click behavior for the remembered launch target even while every card is gray.
    const restartOn = Boolean(config.settings?.restart_on_switch);
    state.switching = true;
    try {
      if (acc.id === config.active_id) {
        // With restart-on-switch the running Antigravity is already this account:
        // bring its window back (restored if minimized) instead of relaunching.
        if (restartOn && await probeAntigravity()) {
          await invoke('focus_antigravity');
          return;
        }
        showToast('Opening {email}…', 4000, acc);
        acceptPanelState(await invoke('launch_active_account'));
        showToast('Launched {email}', 2600, acc);
      } else {
        state.pendingAccountId = acc.id;
        render();
        showToast(restartOn ? 'Switching to {email}…' : 'Selected {email}', 4500, acc);
        acceptPanelState(await invoke('switch_account', { slotId: acc.id }));
        showToast(restartOn ? 'Switched to {email}' : 'Marked {email} as current', 2600, acc);
      }
      if (state.panelVisible) probeAntigravity().catch(() => {});
    } catch (err) {
      showToast(String(err), acc.id === config.active_id ? 4000 : 4500);
    } finally {
      state.pendingAccountId = null;
      state.switching = false;
      render();
    }
  }

  function openManageSheet() {
    renderManageSheet();
    showSheet(manageSheet, manageClose);
  }

  function closeManageSheet() {
    closeManagePalette();
    showSheet(null, moreBtn);
  }

  function showSheet(sheet, focusTarget) {
    setMenuOpen(false);
    manageSheet.hidden = sheet !== manageSheet;
    settingsSheet.hidden = sheet !== settingsSheet;
    renderToastCopy();
    panelEl.classList.toggle('sheet-open', Boolean(sheet));
    render();
    syncMinHeight();
    focusTarget.focus({ preventScroll: true });
  }

  let openPalette = null;
  let markedManageAccounts = '';
  const manageKey = (accounts) => JSON.stringify(accounts.map(({ id, email, color }) => [id, email, color]));

  function closeManagePalette() {
    if (!openPalette) return;
    openPalette.trigger.setAttribute('aria-expanded', 'false');
    openPalette.el.remove();
    openPalette = null;
  }

  function colorSwatch(palette) {
    const swatch = document.createElement('span');
    swatch.className = 'manage-color-swatch';
    swatch.setAttribute('aria-hidden', 'true');
    swatch.style.setProperty('--swatch', palette.dot);
    return swatch;
  }

  function toggleManagePalette(account, index, entry, trigger, swatch) {
    if (openPalette?.trigger === trigger) {
      closeManagePalette();
      return;
    }
    closeManagePalette();
    const el = document.createElement('div');
    el.className = 'manage-palette';
    el.setAttribute('role', 'group');
    el.setAttribute('aria-label', tr('Color for {email}', account));
    const choices = [null, ...PALETTES].map((palette) => {
      const color = palette?.id ?? null;
      const choice = document.createElement('button');
      choice.type = 'button';
      choice.className = palette ? 'manage-color-choice' : 'manage-color-choice auto';
      const label = tr(palette?.label ?? 'Auto (cycle colors)');
      choice.title = label;
      choice.setAttribute('aria-label', label);
      if (palette) choice.appendChild(colorSwatch(palette));
      else choice.textContent = tr('Auto');
      choice.addEventListener('click', async () => {
        if (state.accountMutation || (account.color ?? null) === color) return;
        state.accountMutation = true;
        try {
          acceptPanelState(await invoke('set_account_color', { slotId: account.id, color }));
          markedManageAccounts = manageKey(state.panelState.config.accounts);
          // Keep the open palette and its focus stable while the account card repaints.
          account.color = color;
          applyManageColor(account, index, entry, swatch);
          reflectChoice();
          render();
          if (palette) showToast('Color set to {color}', 2600, { color: palette.label });
          else showToast('Automatic color restored');
        } catch (err) {
          showToast(String(err), 4000);
        } finally {
          state.accountMutation = false;
        }
      });
      el.appendChild(choice);
      return { color, choice };
    });
    function reflectChoice() {
      for (const { color, choice } of choices) {
        choice.setAttribute('aria-pressed', String((account.color ?? null) === color));
      }
    }
    reflectChoice();
    openPalette = { el, trigger };
    trigger.setAttribute('aria-expanded', 'true');
    entry.after(el);
    el.scrollIntoView({ block: 'nearest' });
  }

  function applyManageColor(account, index, entry, swatch) {
    const palette = paletteFor(account, index);
    entry.style.setProperty('--row-color', palette.dot);
    swatch.style.setProperty('--swatch', palette.dot);
  }

  function renderManageSheet() {
    if (!state.panelState) return;
    const { accounts } = state.panelState.config;
    markedManageAccounts = manageKey(accounts);
    const oldScroll = manageBody.scrollTop;
    closeManagePalette();
    const entries = document.createDocumentFragment();

    if (!accounts.length) {
      const empty = document.createElement('p');
      empty.className = 'manage-empty';
      empty.textContent = tr('No saved accounts. Sign in to Antigravity and capture the current login.');
      entries.appendChild(empty);
    }

    accounts.forEach((account, index) => {
      const entry = document.createElement('div');
      entry.className = 'manage-entry';
      const row = document.createElement('button');
      row.type = 'button';
      row.className = 'manage-account-button';
      row.setAttribute('aria-label', `Customize color for ${account.email}`);
      row.setAttribute('aria-expanded', 'false');

      const email = document.createElement('span');
      email.className = 'manage-email';
      email.textContent = account.email;
      email.title = account.email;
      const label = document.createElement('span');
      label.className = 'manage-color-label';
      label.textContent = tr('Color');
      const swatch = colorSwatch(paletteFor(account, index));
      applyManageColor(account, index, entry, swatch);
      row.append(swatch, email, label);
      row.addEventListener('click', () => toggleManagePalette(account, index, entry, row, swatch));

      const remove = document.createElement('button');
      remove.type = 'button';
      remove.className = 'manage-remove';
      remove.textContent = tr('Remove');
      remove.setAttribute('aria-label', `Remove ${account.email}`);
      remove.addEventListener('click', async () => {
        if (state.accountMutation) return;
        state.accountMutation = true;
        try {
          acceptPanelState(await invoke('remove_account', { slotId: account.id }));
          render();
          renderManageSheet();
          showToast('Removed account');
        } catch (err) {
          showToast(String(err));
        } finally {
          state.accountMutation = false;
        }
      });
      entry.append(row, remove);
      entries.appendChild(entry);
    });

    manageBody.replaceChildren(entries);
    manageBody.classList.toggle('is-scrollable', accounts.length > 3);
    manageBody.scrollTop = oldScroll;
  }

  function openSettingsSheet() {
    closeManagePalette();
    if (state.panelState) {
      const s = state.panelState.config.settings;
      setAutostart.checked = Boolean(state.panelState.autostart_enabled);
      setPanelPinned.checked = Boolean(s.panel_pinned);
      setAutoRefresh.checked = s.auto_refresh_on_chat !== false;
      setHotkey.value = s.panel_hotkey || 'Alt+A';
      setExePath.value = s.antigravity_exe || '';
      setExePath.placeholder = state.panelState.default_exe || tr('Auto-detected Antigravity.exe');
    }
    invoke('get_update_info').then(acceptUpdate).catch(() => {});
    showSheet(settingsSheet, settingsClose);
  }

  function closeSettingsSheet() {
    showSheet(null, moreBtn);
  }

  moreBtn.addEventListener('click', (e) => {
    e.stopPropagation();
    setMenuOpen(!state.menuOpen);
  });

  addCurrentBtn.addEventListener('click', handleAddCurrentAccount);

  reloginBtn.addEventListener('click', async () => {
    showToast('Signing out & opening fresh Antigravity login…', 4500);
    try {
      acceptPanelState(await invoke('sign_out_and_relogin'));
      render();
      showToast('Sign in inside Antigravity, then click + Capture current login', 5000);
    } catch (err) {
      showToast(String(err), 4200);
    }
  });

  let refreshingQuota = false;
  menuRefresh.addEventListener('click', async () => {
    setMenuOpen(false);
    if (refreshingQuota) return;
    refreshingQuota = true;
    showToast('Checking Gemini quotas with the CLI…', 30000);
    try {
      const res = await invoke('refresh_cli_quota');
      if (res?.state) {
        acceptPanelState(res.state);
        render();
      } else {
        await refreshState();
      }
      if (res?.matched_account) {
        showToast('Updated quotas for {email}', 3200, { email: res.email });
      } else if (res?.email) {
        showToast('Signed in as {email} (not in panel)', 5200, { email: res.email });
      }
    } catch (err) {
      showToast(String(err), 4500);
    } finally {
      refreshingQuota = false;
    }
  });

  menuManage.addEventListener('click', openManageSheet);

  menuRestart.addEventListener('click', async () => {
    if (!state.panelState) return;
    const next = !state.panelState.config.settings.restart_on_switch;
    try {
      acceptPanelState(await invoke('set_restart_on_switch', { enabled: next }));
      render();
    } catch (err) {
      showToast(String(err));
    }
  });

  menuSettings.addEventListener('click', openSettingsSheet);
  manageClose.addEventListener('click', closeManageSheet);
  settingsClose.addEventListener('click', closeSettingsSheet);

  setAutostart.addEventListener('change', async () => {
    const before = Boolean(state.panelState?.autostart_enabled);
    setAutostart.disabled = true;
    try {
      acceptPanelState(await invoke('set_autostart', { enabled: setAutostart.checked }));
      setAutostart.checked = Boolean(state.panelState.autostart_enabled);
      showToast(setAutostart.checked ? 'Enabled startup launch' : 'Disabled startup launch');
    } catch (err) {
      setAutostart.checked = before;
      showToast(String(err), 4000);
    } finally {
      setAutostart.disabled = false;
    }
  });

  setPanelPinned.addEventListener('change', async () => {
    const enabled = setPanelPinned.checked;
    setPanelPinned.disabled = true;
    try {
      await invoke('set_panel_pinned', { enabled });
      if (state.panelState) {
        state.panelState.config.settings.panel_pinned = enabled;
        panelStateRevision++;
      }
      render();
      scheduleBackdropTick(visibilityRevision);
      showToast(enabled ? 'Panel pinned' : 'Panel unpinned');
    } catch (err) {
      setPanelPinned.checked = !enabled;
      showToast(String(err), 4000);
    } finally {
      setPanelPinned.disabled = false;
    }
  });

  setAutoRefresh.addEventListener('change', async () => {
    const enabled = setAutoRefresh.checked;
    setAutoRefresh.disabled = true;
    try {
      acceptPanelState(await invoke('set_auto_refresh_on_chat', { enabled }));
      setAutoRefresh.checked = Boolean(state.panelState?.config.settings.auto_refresh_on_chat);
      showToast(enabled ? 'Auto quota sync enabled' : 'Auto quota sync paused');
    } catch (err) {
      setAutoRefresh.checked = !enabled;
      showToast(String(err), 4000);
    } finally {
      setAutoRefresh.disabled = false;
    }
  });

  setHotkey.addEventListener('keydown', (event) => {
    if (event.key === 'Enter' && !event.isComposing) {
      event.preventDefault();
      setHotkeyBtn.click();
    }
  });
  setHotkeyBtn.addEventListener('click', async () => {
    setHotkeyBtn.disabled = setHotkey.disabled = true;
    try {
      const shortcut = await invoke('set_panel_hotkey', { shortcut: setHotkey.value });
      setHotkey.value = shortcut;
      if (state.panelState) {
        state.panelState.config.settings.panel_hotkey = shortcut;
        panelStateRevision++;
      }
      showToast('Shortcut set to {shortcut}', 2600, { shortcut });
    } catch (err) {
      showToast(String(err), 4200);
    } finally {
      setHotkeyBtn.disabled = setHotkey.disabled = false;
    }
  });

  setLanguage.addEventListener('change', async () => {
    setLanguage.disabled = true;
    try {
      acceptPanelState(await invoke('set_app_language', { language: setLanguage.value }));
      render();
    } catch (err) {
      setLanguage.value = language();
      showToast(String(err));
    } finally {
      setLanguage.disabled = false;
    }
  });

  checkUpdateBtn.addEventListener('click', async () => {
    checkUpdateBtn.disabled = true;
    const download = updateInfo?.status === 'available';
    checkingUpdate = !download;
    renderUpdate();
    try {
      if (download) {
        await invoke('open_update_download');
      } else {
        acceptUpdate(await invoke('check_update'));
      }
    } catch {
      showToast('Unable to check right now');
    } finally {
      checkUpdateBtn.disabled = false;
      checkingUpdate = false;
      renderUpdate();
    }
  });

  setSaveBtn.addEventListener('click', async () => {
    try {
      acceptPanelState(await invoke('update_settings', {
        antigravityExe: setExePath.value.trim() || null,
      }));
      render();
      closeSettingsSheet();
      showToast('Settings saved');
    } catch (err) {
      showToast(String(err), 4000);
    }
  });

  setShortcutBtn.addEventListener('click', async () => {
    try {
      await invoke('create_shortcut');
      showToast('Desktop shortcut created');
    } catch (err) {
      showToast(String(err), 4000);
    }
  });

  setQuitBtn.addEventListener('click', () => {
    invoke('quit_app');
  });

  window.addEventListener('focus', () => setEngagement({ windowFocused: true }));
  window.addEventListener('blur', () => setEngagement({ windowFocused: false }));
  stageEl.addEventListener('pointerenter', () => setEngagement({ pointerInside: true }));
  stageEl.addEventListener('pointerleave', () => setEngagement({ pointerInside: false }));

  document.addEventListener('click', (e) => {
    if (e.target === stageEl) {
      if (!state.panelState?.config.settings.panel_pinned) invoke('hide_panel');
      return;
    }
    if (state.menuOpen && !menuEl.contains(e.target) && !moreBtn.contains(e.target)) {
      setMenuOpen(false);
    }
  });

  document.addEventListener('mousedown', () => document.body.classList.remove('kb-nav'));
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Tab' || e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      document.body.classList.add('kb-nav');
    }
    if (e.key === 'Escape') {
      if (!manageSheet.hidden) {
        if (openPalette) {
          const trigger = openPalette.trigger;
          closeManagePalette();
          trigger.focus();
          return;
        }
        closeManageSheet();
        return;
      }
      if (!settingsSheet.hidden) {
        closeSettingsSheet();
        return;
      }
      if (state.menuOpen) {
        setMenuOpen(false);
        moreBtn.focus();
        return;
      }
      invoke('hide_panel');
      return;
    }

    if (
      (e.key === 'ArrowDown' || e.key === 'ArrowUp') &&
      manageSheet.hidden &&
      settingsSheet.hidden &&
      !state.menuOpen &&
      rowRefs.length > 0
    ) {
      const idx = rowRefs.findIndex((r) => r.btn === document.activeElement);
      if (idx !== -1) {
        e.preventDefault();
        const len = rowRefs.length;
        const next = (idx + (e.key === 'ArrowDown' ? 1 : len - 1)) % len;
        rowRefs[next].btn.focus();
      }
    }
  });

  let visibilityEventReceived = false;
  let backdropEventReceived = false;
  Promise.all([
    listen('update-status', (ev) => acceptUpdate(ev.payload)),
    listen('panel-visibility', (ev) => {
      visibilityEventReceived = true;
      setPanelVisible(Boolean(ev.payload));
    }),
    listen('state-changed', () => {
      if (state.panelVisible) refreshState();
    }),
    listen('backdrop-dirty', () => {
      if (state.panelVisible) refreshVisibleBackdrop(visibilityRevision);
    }),
    listen('backdrop-updated', (ev) => {
      backdropEventReceived = true;
      glass.apply(ev.payload);
    }),
  ]).then(async () => {
    // Catch a native show that happened before WebView listeners were ready.
    const visible = await tauri?.window?.getCurrentWindow().isVisible();
    if (!visibilityEventReceived) setPanelVisible(Boolean(visible));
    if (!backdropEventReceived && visible) {
      const cap = await invoke('get_backdrop');
      if (!backdropEventReceived && cap) glass.apply(cap);
    }
  }).catch((err) => showToast(String(err)));
})();
