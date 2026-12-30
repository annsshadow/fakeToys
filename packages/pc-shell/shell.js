// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 统一主壳浏览器逻辑：工作台 / 同源 iframe 挂载 / 主题权威 / 命令面板 / postMessage 桥。
 * 零依赖；除 core.mjs 与 shared-pc-theme/index.mjs 外不引入任何模块。
 */
import {
  APP_ROUTES, SUB_APPS, IFRAME_APPS, SCENES, STORAGE_KEY, PROTOCOL, VERSION,
  getApp, parseShellRoute, buildShellHref, buildTopLevelHref,
  formatFrameRoute,
  readStoredTheme, writeStoredTheme, createEnvelope, validateEnvelope,
  buildThemeSyncPayload, buildCommands, filterCommands,
  FLUIDITY_LIMITS, summarizeFluidity,
} from './core.mjs';
import PctTheme from '../shared-pc-theme/index.mjs';
import { loadPctFx, setPctFxPaused } from '../shared-pc-theme/fx/loader.js';

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => Array.from(document.querySelectorAll(selector));

// 部署在子路径（如测试服 `/pct-shell/`）时，路由解析与 history 写入都带上该 base。
const SHELL_BASE = (() => {
  try {
    return new URL('.', import.meta.url).pathname;
  } catch {
    return '/';
  }
})();

const els = {
  topnav: $('#pct-topnav'),
  cmdTrigger: $('#pct-cmd-trigger'),
  themeToggle: $('#pct-theme-toggle'),
  main: $('#pct-main'),
  workbench: $('#pct-workbench'),
  workbenchTheme: $('#pct-workbench-theme'),
  pcGrid: $('#pct-pc-grid'),
  h5Grid: $('#pct-h5-grid'),
  frameSection: $('#pct-frame-section'),
  frameTitle: $('#pct-frame-title'),
  frameRoute: $('#pct-frame-route'),
  frameState: $('#pct-frame-state'),
  frameStateText: $('#pct-frame-state-text'),
  frameRetry: $('#pct-frame-retry'),
  frameOpen: $('#pct-frame-open'),
  frame: $('#pct-frame'),
  overlay: $('#pct-frame-overlay'),
  spinner: $('#pct-frame-spinner'),
  overlayTitle: $('#pct-frame-overlay-title'),
  overlayMsg: $('#pct-frame-overlay-msg'),
  errorActions: $('#pct-frame-error-actions'),
  errorRetry: $('#pct-frame-error-retry'),
  errorOpen: $('#pct-frame-error-open'),
  cmdScrim: $('#pct-command-scrim'),
  cmd: $('#pct-command'),
  cmdInput: $('#pct-cmd-input'),
  cmdList: $('#pct-cmd-list'),
  cmdEmpty: $('#pct-cmd-empty'),
  toasts: $('#pct-toasts'),
};

let state = readStoredTheme(window.localStorage);
let activeApp = APP_ROUTES[0];
let initialPath = null;
let remoteCommands = [];
let selectedIndex = 0;
let visibleCommands = [];
let lastFocus = null;
let frameSeen = new Set();
let frameReady = false;
let syncSent = false;
let initialPathDelivered = false;
let loadTimer = null;
let handshakeTimer = null;
let handshakeAttempts = 0;
let mountSeq = 0;
let fallbackTriggered = false;
let expectedFrameSrc = '';
let frameSrcSetAt = 0;
let fluidityBreached = false;
let activeTransition = null;

function toast(message) {
  if (!els.toasts) return;
  const node = document.createElement('div');
  node.className = 'pct-toast pct-glass-strong';
  const dot = document.createElement('span');
  dot.className = 'pct-status-dot';
  dot.setAttribute('aria-hidden', 'true');
  const text = document.createElement('span');
  text.textContent = message;
  node.append(dot, text);
  els.toasts.appendChild(node);
  window.setTimeout(() => node.remove(), 3400);
}

/** 运行流畅守卫：PerformanceObserver 采样 INP / CLS / 长任务，超阈值自动停帧（m00833）。 */
const fluidityGuard = (() => {
  const MAX_SAMPLES = 200;
  const samples = { interactions: [], shifts: [], longTasks: [] };
  function push(bucket, value) {
    if (!Number.isFinite(value)) return;
    bucket.push(value);
    if (bucket.length > MAX_SAMPLES) bucket.shift();
  }

  function observe() {
    window.__PCT_FLUIDITY__ = summarizeFluidity(samples);
    if (typeof PerformanceObserver === 'undefined') return;
    const specs = [
      { type: 'longtask', bucket: samples.longTasks, read: (e) => e.duration },
      { type: 'layout-shift', bucket: samples.shifts, read: (e) => (e.hadRecentInput ? null : e.value) },
      { type: 'event', bucket: samples.interactions, read: (e) => e.duration },
    ];
    for (const spec of specs) {
      try {
        const observer = new PerformanceObserver((list) => {
          for (const entry of list.getEntries()) push(spec.bucket, spec.read(entry));
          const summary = summarizeFluidity(samples);
          window.__PCT_FLUIDITY__ = summary;
          if (!summary.ok && !fluidityBreached) {
            fluidityBreached = true;
            setPctFxPaused(true); // 立即停掉共享包 Canvas 环境动效，把帧预算还给交互
            console.warn('[pct-fluidity] 运行流畅超阈值，已暂停环境动效：', summary.violations.join('；'));
          }
        });
        observer.observe({ type: spec.type, buffered: true });
      } catch {
        // 浏览器不支持该 entryType 时跳过，不阻断主壳启动
      }
    }
  }
  return { observe, limits: FLUIDITY_LIMITS };
})();

function syncControls() {
  if (els.themeToggle) {
    const light = state.theme === 'light';
    els.themeToggle.setAttribute('aria-pressed', String(light));
    els.themeToggle.setAttribute('aria-label', light ? '当前亮色，切换为暗色主题' : '当前暗色，切换为亮色主题');
    els.themeToggle.title = light ? '切换为暗色' : '切换为亮色';
  }
  if (els.workbenchTheme) {
    els.workbenchTheme.textContent = `GLASS · ${state.theme === 'dark' ? '暗色' : '亮色'} · ${state.scene.toUpperCase()}`;
  }
}

function postToFrame(type, payload) {
  const frame = els.frame;
  if (!frame || !frame.contentWindow || activeApp.mount !== 'iframe') return false;
  try {
    frame.contentWindow.postMessage(createEnvelope(type, payload), window.location.origin);
    return true;
  } catch (err) {
    return false;
  }
}

function sendThemeSync(includeInitialPath = false) {
  const payload = buildThemeSyncPayload(state, includeInitialPath && !initialPathDelivered ? initialPath : null);
  if (payload.initialPath) initialPathDelivered = true;
  syncSent = postToFrame('pct:theme-sync', payload) || syncSent;
}

function applyState(options = {}) {
  state = writeStoredTheme(window.localStorage, state);
  PctTheme.applyTheme(document.documentElement, state);
  syncControls();
  if (options.broadcast !== false && activeApp.mount === 'iframe') sendThemeSync(false);
}

/** 场景切换：document.startViewTransition + ::view-transition-new(root) 圆形扩散，受 prefers-reduced-motion 保护。 */
function switchScene(scene, origin) {
  if (!SCENES.includes(scene) || scene === state.scene) return;
  const commit = () => {
    state.scene = scene;
    applyState();
  };
  if (typeof document.startViewTransition !== 'function'
    || PctTheme.prefersReducedMotion() || state.paused) {
    commit();
    return;
  }
  if (activeTransition) {
    try { activeTransition.skipTransition(); } catch { /* 忽略已结束转场 */ }
    activeTransition = null;
  }
  const el = origin instanceof Element ? origin
    : (origin && origin.target instanceof Element ? origin.target : null);
  const point = origin && typeof origin.clientX === 'number' ? origin : null;
  const rect = el ? el.getBoundingClientRect() : null;
  const x = point && point.clientX > 0 ? point.clientX
    : (rect ? rect.left + rect.width / 2 : window.innerWidth / 2);
  const y = point && point.clientY > 0 ? point.clientY
    : (rect ? rect.top + rect.height / 2 : 40);
  document.documentElement.style.setProperty('--pct-vt-x', `${Math.round(x)}px`);
  document.documentElement.style.setProperty('--pct-vt-y', `${Math.round(y)}px`);
  try {
    const vt = document.startViewTransition(commit);
    activeTransition = vt;
    const done = () => { if (activeTransition === vt) activeTransition = null; };
    vt.finished.then(done, done);
  } catch {
    commit();
  }
}

function setFrameState(text, connected) {
  if (!els.frameState) return;
  if (els.frameStateText) els.frameStateText.textContent = text;
  else els.frameState.textContent = text;
  const dot = els.frameState.querySelector('.pct-status-dot');
  if (dot) dot.dataset.state = connected === false ? 'error' : 'ok';
}

function showOverlay(kind, title, message) {
  if (!els.overlay) return;
  els.overlay.hidden = false;
  els.overlay.dataset.kind = kind;
  els.spinner.hidden = kind !== 'loading';
  els.errorActions.hidden = kind !== 'error';
  els.overlayTitle.textContent = title;
  els.overlayMsg.textContent = message;
}

function hideOverlay() {
  if (!els.overlay) return;
  els.overlay.hidden = true;
  els.overlay.dataset.kind = 'ready';
}

function clearFrameTimers() {
  if (loadTimer) { window.clearTimeout(loadTimer); loadTimer = null; }
  if (handshakeTimer) { window.clearInterval(handshakeTimer); handshakeTimer = null; }
}

function showFrame(app) {
  document.body.dataset.pctFrameActive = 'true';
  els.workbench.hidden = true;
  els.frameSection.hidden = false;
  els.frameTitle.textContent = app.label;
  const route = formatFrameRoute(app, initialPath);
  els.frameRoute.textContent = route.label;
  els.frameRoute.title = route.path;
  els.frameRoute.setAttribute('aria-label', `当前位置：${route.label}`);
  els.frameOpen.href = buildTopLevelHref(app, initialPath);
}

function showWorkbench() {
  document.body.dataset.pctFrameActive = 'false';
  clearFrameTimers();
  frameSeen = new Set();
  frameReady = false;
  syncSent = false;
  initialPathDelivered = false;
  els.frameSection.hidden = true;
  els.workbench.hidden = false;
  try {
    els.frame.src = 'about:blank';
  } catch (_) {
    // 忽略卸载空帧异常
  }
  els.frame.title = '子应用挂载';
}

function mountFrame(app) {
  clearFrameTimers();
  mountSeq += 1;
  const seq = mountSeq;
  frameSeen = new Set();
  frameReady = false;
  syncSent = false;
  initialPathDelivered = false;
  fallbackTriggered = false;
  expectedFrameSrc = '';
  frameSrcSetAt = 0;
  showFrame(app);
  showOverlay('loading', `正在载入 ${app.label}…`, '同源挂载中，完成后自动同步主题与场景。');
  setFrameState('连接中', null);
  els.frame.title = `${app.label} 子应用`;
  els.frame.removeAttribute('src');

  const controller = typeof AbortController === 'function' ? new AbortController() : null;
  const timeout = window.setTimeout(() => controller && controller.abort(), 6000);
  fetch(app.base, { method: 'HEAD', cache: 'no-store', signal: controller ? controller.signal : undefined })
    .then((resp) => {
      window.clearTimeout(timeout);
      if (seq !== mountSeq || activeApp.id !== app.id) return;
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      expectedFrameSrc = app.base;
      frameSrcSetAt = performance.now();
      els.frame.src = app.base;
      loadTimer = window.setTimeout(() => {
        if (seq === mountSeq && !frameReady) {
          showOverlay('error', '子应用响应超时', `${app.label} 未在预期时间内完成载入，请检查代理或重新启动对应服务。`);
          setFrameState('载入超时', false);
        }
      }, 20000);
    })
    .catch((err) => {
      window.clearTimeout(timeout);
      if (seq !== mountSeq || activeApp.id !== app.id) return;
      const reason = err && err.name === 'AbortError' ? '连接超时' : (err && err.message) || '网络不可用';
      showOverlay('error', '无法连接子应用', `${app.label}（${app.base}）暂不可用：${reason}。主壳与其他子应用不受影响。`);
      setFrameState('连接失败', false);
    });
}

function handleIframeLoad() {
  if (activeApp.mount !== 'iframe') return;
  let frameHref = '';
  try {
    const win = els.frame.contentWindow;
    frameHref = win && win.location ? String(win.location.href || '') : '';
  } catch (_) {
    frameHref = '__opaque__';
  }
  // removeAttribute('src') 重置出的 about:blank load 可能晚于目标 src 赋值才派发；
  // 目标导航尚未落地前忽略该残留事件，避免误判嵌入被拒并顶掉主壳。
  if (!expectedFrameSrc || (frameHref === 'about:blank' && performance.now() - frameSrcSetAt < 2500)) return;
  clearFrameTimers();
  handshakeAttempts = 0;
  if (isFrameEmbeddingBlocked()) {
    fallbackToTopLevel();
    return;
  }
  sendThemeSync(true);
  handshakeTimer = window.setInterval(() => {
    handshakeAttempts += 1;
    if (frameReady || handshakeAttempts > 6) {
      window.clearInterval(handshakeTimer);
      handshakeTimer = null;
      if (!frameReady) {
        const blocked = isFrameEmbeddingBlocked()
          && (!frameSrcSetAt || performance.now() - frameSrcSetAt >= 2500);
        if (blocked) {
          fallbackToTopLevel();
          return;
        }
        hideOverlay();
        setFrameState('已载入 · 等待适配', null);
        toast(`${activeApp.label} 已载入；主题同步桥接待薄适配器接入`);
      }
      return;
    }
    sendThemeSync(true);
  }, 1200);
}

function isFrameEmbeddingBlocked() {
  try {
    const win = els.frame.contentWindow;
    const doc = els.frame.contentDocument;
    if (!win || !doc || !win.location) return true;
    const href = String(win.location.href || '');
    return !href || href === 'about:blank' || href.indexOf('chrome-error:') === 0;
  } catch (_) {
    // 跨域/不透明源（典型为 X-Frame-Options 或 CSP frame-ancestors 拒绝嵌入）
    return true;
  }
}

function fallbackToTopLevel() {
  if (fallbackTriggered || activeApp.mount !== 'iframe') return;
  fallbackTriggered = true;
  clearFrameTimers();
  const href = buildTopLevelHref(activeApp, initialPath);
  setFrameState('转为顶层同源导航', null);
  window.location.replace(href);
}

function handleReady(payload) {
  if (frameReady) return;
  frameReady = true;
  clearFrameTimers();
  const version = payload && payload.version;
  if (!syncSent) sendThemeSync(true);
  hideOverlay();
  setFrameState(`已同步 · v${version === VERSION ? VERSION : 1}`, true);
}

function handleThemeState(payload) {
  if (!payload || !payload.theme) return;
  const label = payload.theme === 'light' ? '亮色' : '暗色';
  setFrameState(`已同步 · ${label}`, true);
  if (payload.paused !== state.paused || payload.theme !== state.theme) {
    state = writeStoredTheme(window.localStorage, {
      theme: payload.theme === 'light' ? 'light' : 'dark',
      scene: state.scene,
      paused: payload.paused === true,
    });
    PctTheme.applyTheme(document.documentElement, state);
    syncControls();
  }
}

function handleRemoteCommand(payload) {
  if (!payload || typeof payload !== 'object') return;
  const action = payload.action;
  const value = payload.value;
  if (action === 'open-command') {
    openCommandPalette(typeof value === 'string' ? value : '');
    return;
  }
  if (action === 'toggle-theme') {
    state.theme = state.theme === 'dark' ? 'light' : 'dark';
    applyState();
    return;
  }
  if (action === 'toggle-pause') {
    state.paused = !state.paused;
    applyState();
    return;
  }
  if (action === 'set-theme' && (value === 'dark' || value === 'light')) {
    state.theme = value;
    applyState();
    return;
  }
  if (action === 'switch-app' && getApp(value)) {
    navigate(value);
    return;
  }
  if (typeof action === 'string' || typeof payload.label === 'string') {
    remoteCommands.push({
      action: action || 'custom',
      label: payload.label || action,
      value,
      appId: payload.appId || activeApp.id,
    });
    remoteCommands = remoteCommands.slice(-12);
    if (els.cmdScrim && !els.cmdScrim.hidden) renderCommands();
  }
}

function updateNav() {
  $$('#pct-topnav [data-app]').forEach((btn) => {
    const on = btn.dataset.app === activeApp.id;
    btn.setAttribute('aria-current', on ? 'page' : 'false');
    btn.classList.toggle('is-active', on);
  });
}

function navigate(appId, path = null, options = {}) {
  const app = getApp(appId);
  if (!app) return;
  const nextPath = path && path.startsWith('/') && !path.startsWith('//') ? path : null;
  const href = buildShellHref(app.id, nextPath, SHELL_BASE);
  const sameApp = app.id === activeApp.id;
  const samePath = nextPath === initialPath;
  activeApp = app;
  initialPath = nextPath;
  if (app.scene !== state.scene) {
    if (app.mount === 'top' || options.silent) {
      state.scene = app.scene;
      applyState({ broadcast: false });
    } else {
      switchScene(app.scene, options.event);
    }
  }
  if (app.mount === 'top') {
    window.location.assign(buildTopLevelHref(app, path));
    return;
  }
  if (!options.fromPopstate && href !== window.location.pathname + window.location.search) {
    window.history.pushState({ appId: app.id, path: nextPath }, '', href);
  }
  updateNav();
  if (app.mount === 'shell') {
    showWorkbench();
    return;
  }
  if (!sameApp || options.reload) {
    mountFrame(app);
  } else {
    showFrame(app);
    if (!samePath && nextPath) {
      postToFrame('pct:navigate', { path: nextPath });
    } else {
      sendThemeSync(false);
    }
  }
  if (!options.silent && app.mount === 'shell' && !sameApp) {
    els.main && els.main.focus && els.main.focus({ preventScroll: true });
  }
}

function renderNav() {
  const navItems = [
    APP_ROUTES[0],
    getApp('oa4rust'),
    getApp('laiyipao-admin'),
    getApp('augmentor'),
    getApp('oa4rust-h5'),
    getApp('laiyipao-h5'),
  ];
  navItems.forEach((app) => {
    if (!app) return;
    const btn = document.createElement('a');
    btn.className = 'pct-nav-item';
    btn.href = app.route;
    btn.dataset.app = app.id;
    btn.textContent = app.label;
    btn.addEventListener('click', (event) => {
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) return;
      event.preventDefault();
      navigate(app.id, null, { event });
    });
    els.topnav.appendChild(btn);
  });
}

function renderCards(target, apps) {
  apps.forEach((app) => {
    const card = document.createElement('a');
    card.className = 'pct-shell-card pct-card pct-spotlight pct-tilt pct-reveal';
    card.href = app.route;
    card.dataset.app = app.id;
    const head = document.createElement('div');
    head.className = 'pct-shell-card-top';
    const glyph = document.createElement('span');
    glyph.className = 'pct-shell-card-mark';
    glyph.setAttribute('aria-hidden', 'true');
    glyph.textContent = app.glyph;
    const tag = document.createElement('span');
    tag.className = 'pct-shell-card-tag pct-pill';
    tag.textContent = app.mount === 'top' ? 'TOP LEVEL' : 'IFRAME';
    head.append(glyph, tag);
    const title = document.createElement('h3');
    title.className = 'pct-shell-card-name';
    title.textContent = app.label;
    const desc = document.createElement('p');
    desc.className = 'pct-shell-card-desc';
    desc.textContent = app.desc;
    const foot = document.createElement('div');
    foot.className = 'pct-shell-card-foot';
    const path = document.createElement('code');
    path.className = 'pct-shell-card-route';
    path.textContent = app.route;
    const cta = document.createElement('span');
    cta.className = 'pct-shell-card-cta';
    cta.textContent = '进入 ↗';
    foot.append(path, cta);
    card.append(head, title, desc, foot);
    card.addEventListener('click', (event) => {
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) return;
      event.preventDefault();
      navigate(app.id, null, { event });
    });
    target.appendChild(card);
  });
}

function renderCommands() {
  const commands = buildCommands({ state, activeAppId: activeApp.id, remoteCommands });
  visibleCommands = filterCommands(commands, els.cmdInput.value);
  if (selectedIndex >= visibleCommands.length) selectedIndex = 0;
  els.cmdList.textContent = '';
  let lastGroup = '';
  let optionIndex = 0;
  visibleCommands.forEach((item) => {
    if (item.group !== lastGroup) {
      lastGroup = item.group;
      const li = document.createElement('li');
      li.className = 'pct-command-group';
      li.setAttribute('role', 'presentation');
      li.textContent = item.group;
      els.cmdList.appendChild(li);
    }
    const index = optionIndex++;
    const li = document.createElement('li');
    li.className = 'pct-command-item';
    li.id = `pct-cmd-opt-${index}`;
    li.setAttribute('role', 'option');
    li.setAttribute('aria-selected', String(index === selectedIndex));
    li.dataset.index = String(index);
    const icon = document.createElement('span');
    icon.className = 'pct-command-icon';
    icon.setAttribute('aria-hidden', 'true');
    icon.textContent = item.icon || '•';
    const label = document.createElement('span');
    label.className = 'pct-command-label';
    label.textContent = item.label;
    const meta = document.createElement('span');
    meta.className = 'pct-command-meta';
    meta.textContent = item.meta || '';
    li.append(icon, label, meta);
    li.addEventListener('mousemove', () => {
      if (selectedIndex !== index) {
        selectedIndex = index;
        syncCommandSelection();
      }
    });
    li.addEventListener('click', (event) => executeCommand(item, event));
    els.cmdList.appendChild(li);
  });
  els.cmdEmpty.hidden = visibleCommands.length > 0;
  syncCommandSelection();
}

function syncCommandSelection() {
  const items = $$('#pct-cmd-list .pct-command-item');
  items.forEach((el, index) => el.setAttribute('aria-selected', String(index === selectedIndex)));
  const active = items[selectedIndex];
  els.cmdInput.setAttribute('aria-activedescendant', active ? active.id : '');
  if (active) active.scrollIntoView({ block: 'nearest' });
}

function openCommandPalette(initialQuery = '') {
  if (els.cmdScrim.hidden) lastFocus = document.activeElement;
  els.cmdScrim.hidden = false;
  els.cmdScrim.classList.add('is-open');
  els.cmd.setAttribute('aria-hidden', 'false');
  els.cmdInput.setAttribute('aria-expanded', 'true');
  els.cmdInput.value = String(initialQuery || '');
  selectedIndex = 0;
  renderCommands();
  els.cmdInput.focus();
}

function closeCommandPalette() {
  if (els.cmdScrim.hidden) return;
  els.cmdScrim.classList.remove('is-open');
  els.cmdScrim.hidden = true;
  els.cmd.setAttribute('aria-hidden', 'true');
  els.cmdInput.setAttribute('aria-expanded', 'false');
  els.cmdInput.setAttribute('aria-activedescendant', '');
  if (lastFocus && typeof lastFocus.focus === 'function' && lastFocus.isConnected) {
    lastFocus.focus({ preventScroll: true });
  }
  lastFocus = null;
}

function executeCommand(item, event) {
  if (!item) return;
  closeCommandPalette();
  switch (item.action) {
    case 'navigate-app':
      navigate(item.value, null, { event });
      break;
    case 'navigate-path':
      if (item.value && item.value.appId) navigate(item.value.appId, item.value.path, { event });
      break;
    case 'toggle-theme':
      state.theme = state.theme === 'dark' ? 'light' : 'dark';
      applyState();
      break;
    case 'toggle-pause':
      state.paused = !state.paused;
      applyState();
      break;
    case 'remote-command':
      handleRemoteCommand(item.value || {});
      break;
    default:
      break;
  }
}

function bindEvents() {
  els.themeToggle.addEventListener('click', () => {
    state.theme = state.theme === 'dark' ? 'light' : 'dark';
    applyState();
  });
  els.cmdTrigger.addEventListener('click', () => openCommandPalette());
  els.frameRetry.addEventListener('click', () => mountFrame(activeApp));
  els.errorRetry.addEventListener('click', () => mountFrame(activeApp));
  els.cmdScrim.addEventListener('click', (event) => {
    if (event.target === els.cmdScrim) closeCommandPalette();
  });
  els.cmdInput.addEventListener('input', () => {
    selectedIndex = 0;
    renderCommands();
  });
  els.cmdInput.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      if (visibleCommands.length) selectedIndex = (selectedIndex + 1) % visibleCommands.length;
      syncCommandSelection();
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      if (visibleCommands.length) selectedIndex = (selectedIndex - 1 + visibleCommands.length) % visibleCommands.length;
      syncCommandSelection();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      executeCommand(visibleCommands[selectedIndex], event);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      closeCommandPalette();
    }
  });
  document.addEventListener('keydown', (event) => {
    if ((event.ctrlKey || event.metaKey) && String(event.key).toLowerCase() === 'k') {
      event.preventDefault();
      if (els.cmdScrim.hidden) openCommandPalette(); else closeCommandPalette();
      return;
    }
    if (event.key === 'Escape' && !els.cmdScrim.hidden) {
      event.preventDefault();
      closeCommandPalette();
      return;
    }
    if (!els.cmdScrim.hidden) return;
    const tag = event.target && event.target.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || (event.target && event.target.isContentEditable)) return;
    if (event.key === '1' || event.key === '2' || event.key === '3') {
      const app = IFRAME_APPS[Number(event.key) - 1];
      if (app) navigate(app.id, null, { event });
    } else if (String(event.key).toLowerCase() === 'p') {
      state.paused = !state.paused;
      applyState();
    } else if (event.key === '?') {
      openCommandPalette();
    }
  });
  els.frame.addEventListener('load', handleIframeLoad);
  window.addEventListener('message', (event) => {
    const check = validateEnvelope(event.data, {
      origin: event.origin,
      expectedOrigin: window.location.origin,
      source: event.source,
      expectedSource: els.frame.contentWindow,
      seen: frameSeen,
    });
    if (!check.ok) return;
    const message = check.message;
    const payload = message.payload || {};
    if (message.type === 'pct:ready') handleReady(payload);
    else if (message.type === 'pct:theme-state') handleThemeState(payload);
    else if (message.type === 'pct:command') handleRemoteCommand(payload);
  });
  window.addEventListener('popstate', () => {
    const parsed = parseShellRoute(window.location.pathname, window.location.search, SHELL_BASE);
    navigate(parsed.app.id, parsed.initialPath, { fromPopstate: true });
  });
}

function bootstrap() {
  renderNav();
  renderCards(els.pcGrid, IFRAME_APPS);
  renderCards(els.h5Grid, SUB_APPS.filter((app) => app.mount === 'top'));
  bindEvents();
  applyState({ broadcast: false });
  fluidityGuard.observe();
  loadPctFx();
  const parsed = parseShellRoute(window.location.pathname, window.location.search, SHELL_BASE);
  navigate(parsed.app.id, parsed.initialPath, { fromPopstate: true, silent: true });
  if (window.location.protocol === 'file:') {
    toast('请通过主壳服务 http://127.0.0.1:4173 打开以启用同源代理');
  }
}

bootstrap();
