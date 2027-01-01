// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 统一主壳纯逻辑：路由表、主题权威、pct-shell v1 消息校验与命令目录。
 * 零依赖、ES2020，不触碰 DOM，便于 node --test 直接验收。
 */
export const PROTOCOL = 'pct-shell';
export const VERSION = 1;
export const STORAGE_KEY = 'pct-theme';
export const THEMES = ['dark', 'light'];
export const SCENES = ['oa', 'game', 'ai'];
export const MESSAGE_TYPES = [
  'pct:ready',
  'pct:theme-sync',
  'pct:theme-state',
  'pct:navigate',
  'pct:command',
];

/** 主壳同源路由表；三 PC 应用保留既有 Vite base，由同源 iframe 挂载。 */
export const APP_ROUTES = [
  {
    id: 'workbench',
    label: '统一工作台',
    route: '/',
    base: '/',
    scene: 'oa',
    mount: 'shell',
    glyph: '✦',
    desc: '五端统一入口、主题权威与命令面板',
  },
  {
    id: 'oa4rust',
    label: 'oa4rust',
    route: '/apps/oa4rust',
    base: '/oa4rust/',
    scene: 'oa',
    mount: 'iframe',
    glyph: '◈',
    desc: '协作工作流 · Vue 3 + Tailwind v4',
    deepLinks: [
      { path: '/workbench/today', label: '今日概览' },
      { path: '/workbench/todo', label: '我的待办' },
      { path: '/approval/todo', label: '待我审批' },
    ],
  },
  {
    id: 'laiyipao-admin',
    label: 'laiyipao-admin',
    route: '/apps/laiyipao-admin',
    base: '/laiyipao-admin/',
    scene: 'game',
    mount: 'iframe',
    glyph: '✧',
    desc: '运营数据看板 · Vue 3 + Element Plus',
    deepLinks: [
      { path: '/admin/dashboard', label: '数据看板' },
      { path: '/wiki', label: '玩家玩法文档站' },
    ],
  },
  {
    id: 'augmentor',
    label: 'augmentor',
    route: '/apps/augmentor',
    base: '/augmentor/',
    scene: 'ai',
    mount: 'iframe',
    glyph: '⌘',
    desc: '智能创作工作台 · React + AntD',
    deepLinks: [
      { path: '/dashboard', label: '资源总览' },
      { path: '/augment', label: '数据增强' },
      { path: '/quality', label: '质量核验' },
    ],
  },
  {
    id: 'oa4rust-h5',
    label: 'oa4rust-h5',
    route: '/apps/oa4rust-h5',
    base: '/oa4rust-h5/',
    scene: 'oa',
    mount: 'top',
    glyph: '▣',
    desc: 'uni-app H5 · 顶层同源导航',
  },
  {
    id: 'laiyipao-h5',
    label: 'laiyipao-h5',
    route: '/apps/laiyipao-h5',
    base: '/laiyipao-h5/',
    scene: 'game',
    mount: 'top',
    glyph: '▤',
    desc: 'uni-app H5 · 顶层同源导航',
  },
];

export const IFRAME_APPS = APP_ROUTES.filter((app) => app.mount === 'iframe');
export const SUB_APPS = APP_ROUTES.filter((app) => app.id !== 'workbench');

export function getApp(appId) {
  return APP_ROUTES.find((app) => app.id === appId) || null;
}

export function normalizePath(pathname) {
  const clean = String(pathname || '/').split('?')[0].split('#')[0];
  if (clean.length > 1 && clean.endsWith('/')) return clean.slice(0, -1);
  return clean || '/';
}

/** 部署子路径前缀（如 `/pct-shell/` → `/pct-shell`）；根路径返回空串。 */
export function normalizeBase(base = '/') {
  let clean = String(base || '/').split('?')[0].split('#')[0].trim();
  if (!clean.startsWith('/')) clean = `/${clean}`;
  while (clean.length > 1 && clean.endsWith('/')) clean = clean.slice(0, -1);
  return clean === '/' ? '' : clean;
}

/** 解析主壳路由与深链；拒绝 // 开头的开放重定向路径。 */
export function parseShellRoute(pathname, search = '', base = '/') {
  const prefix = normalizeBase(base);
  let normalized = normalizePath(pathname);
  if (prefix) {
    if (normalized === prefix) normalized = '/';
    else if (normalized.startsWith(`${prefix}/`)) normalized = normalized.slice(prefix.length);
    else normalized = '/';
  }
  const app = APP_ROUTES.find((item) => item.route === normalized) || APP_ROUTES[0];
  const params = new URLSearchParams(String(search || '').replace(/^\?/, ''));
  const raw = params.get('path');
  const initialPath = raw && raw.startsWith('/') && !raw.startsWith('//') ? raw : null;
  return { app, route: normalized, initialPath };
}

export function buildShellHref(appId, initialPath, base = '/') {
  const app = getApp(appId);
  if (!app) return null;
  const prefix = normalizeBase(base);
  const route = prefix
    ? (app.route === '/' ? `${prefix}/` : `${prefix}${app.route}`)
    : app.route;
  const valid = initialPath && initialPath.startsWith('/') && !initialPath.startsWith('//')
    ? initialPath
    : null;
  return valid ? `${route}?path=${encodeURIComponent(valid)}` : route;
}

/** 顶层同源导航目标；深链以查询参数传递，由薄适配器消费一次后清理。 */
export function buildTopLevelHref(app, initialPath) {
  const valid = initialPath && initialPath.startsWith('/') && !initialPath.startsWith('//')
    ? initialPath
    : null;
  return valid ? `${app.base}?path=${encodeURIComponent(valid)}` : app.base;
}

/** 主壳工具条统一面包屑：深链命中目录时显示中文标签，否则显示路径；path 为同源完整路径。 */
export function formatFrameRoute(app, initialPath) {
  if (!app) return { label: '', path: '' };
  const valid = initialPath && initialPath.startsWith('/') && !initialPath.startsWith('//')
    ? initialPath
    : null;
  const base = String(app.base || '/');
  if (!valid) return { label: base, path: base };
  const link = (app.deepLinks || []).find((item) => item.path === valid);
  const prefix = base.endsWith('/') ? base.slice(0, -1) : base;
  return {
    label: link ? link.label : valid,
    path: `${prefix}${valid}`,
  };
}

export function defaultThemeState() {
  return { theme: 'dark', scene: 'oa', paused: false };
}

/** 读取权威主题；只接受 v5 精简字段，忽略任何历史档位/材质键。 */
export function readStoredTheme(storage) {
  const fallback = defaultThemeState();
  if (!storage) return fallback;
  let parsed;
  try {
    parsed = JSON.parse(storage.getItem(STORAGE_KEY) || 'null');
  } catch (_) {
    return fallback;
  }
  if (!parsed || typeof parsed !== 'object') return fallback;
  return {
    theme: THEMES.indexOf(parsed.theme) >= 0 ? parsed.theme : fallback.theme,
    scene: SCENES.indexOf(parsed.scene) >= 0 ? parsed.scene : fallback.scene,
    paused: parsed.paused === true,
  };
}

/** 写入权威主题；固定三字段，绝不落盘降级选项。 */
export function writeStoredTheme(storage, state) {
  if (!storage) return defaultThemeState();
  const next = {
    theme: THEMES.indexOf(state.theme) >= 0 ? state.theme : 'dark',
    scene: SCENES.indexOf(state.scene) >= 0 ? state.scene : 'oa',
    paused: state.paused === true,
  };
  try {
    storage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch (_) {
    // 隐私模式下存储不可写，仍以内存态运行
  }
  return next;
}

export function createEnvelope(type, payload = {}, id) {
  return {
    protocol: PROTOCOL,
    version: VERSION,
    type,
    id: typeof id === 'string' && id ? id : `shell-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
    payload,
  };
}

/** 严格同源信封校验：origin、source、version、type、id 去重。 */
export function validateEnvelope(data, options = {}) {
  const {
    origin,
    expectedOrigin,
    source,
    expectedSource,
    seen,
  } = options;
  if (origin !== expectedOrigin) return { ok: false, reason: 'origin' };
  if (expectedSource && source !== expectedSource) return { ok: false, reason: 'source' };
  if (!data || typeof data !== 'object') return { ok: false, reason: 'shape' };
  if (data.protocol !== PROTOCOL || data.version !== VERSION) return { ok: false, reason: 'protocol' };
  if (typeof data.id !== 'string' || !data.id) return { ok: false, reason: 'id' };
  if (MESSAGE_TYPES.indexOf(data.type) < 0) return { ok: false, reason: 'type' };
  if (seen) {
    if (seen.has(data.id)) return { ok: false, reason: 'duplicate' };
    seen.add(data.id);
  }
  return { ok: true, message: data };
}

/** 主题下推给子应用；scene='inherit' 表示子应用固定使用自身归属场景。 */
export function buildThemeSyncPayload(state, initialPath) {
  const payload = { theme: state.theme, scene: 'inherit', paused: state.paused };
  if (initialPath && initialPath.startsWith('/') && !initialPath.startsWith('//')) {
    payload.initialPath = initialPath;
  }
  return payload;
}

/** 命令目录：五端入口、深链、主题/暂停与子应用上报的快捷指令。 */
export function buildCommands({ state, activeAppId, remoteCommands = [] }) {
  const commands = [];
  SUB_APPS.forEach((app) => {
    commands.push({
      id: `app:${app.id}`,
      group: '切换应用',
      label: app.label,
      meta: app.route,
      icon: app.glyph,
      keywords: `${app.id} ${app.desc} ${app.scene}`,
      action: 'navigate-app',
      value: app.id,
    });
  });
  APP_ROUTES.forEach((app) => {
    (app.deepLinks || []).forEach((link) => {
      commands.push({
        id: `path:${app.id}:${link.path}`,
        group: '深链导航',
        label: `${app.label} · ${link.label}`,
        meta: link.path,
        icon: '↗',
        keywords: `${app.id} ${link.path} ${link.label}`,
        action: 'navigate-path',
        value: { appId: app.id, path: link.path },
      });
    });
  });
  commands.push({
    id: 'theme:toggle',
    group: '主题与动效',
    label: state.theme === 'dark' ? '切换到亮色主题' : '切换到暗色主题',
    meta: state.theme === 'dark' ? 'dark → light' : 'light → dark',
    icon: '◐',
    keywords: 'theme dark light 暗 亮',
    action: 'toggle-theme',
  });
  commands.push({
    id: 'motion:pause',
    group: '主题与动效',
    label: state.paused ? '继续环境动效' : '暂停环境动效',
    meta: state.paused ? 'resume' : 'pause',
    icon: '⏸',
    keywords: 'pause resume 暂停 继续',
    action: 'toggle-pause',
  });
  remoteCommands.forEach((entry, index) => {
    commands.push({
      id: `remote:${index}:${entry.appId || 'child'}`,
      group: '子应用指令',
      label: entry.label || entry.action || '子应用指令',
      meta: entry.appId || 'child',
      icon: '⌁',
      keywords: `${entry.action || ''} ${entry.value || ''} ${entry.appId || ''}`,
      action: 'remote-command',
      value: entry,
    });
  });
  return commands;
}

export function filterCommands(commands, query) {
  const q = String(query || '').trim().toLowerCase();
  if (!q) return commands;
  return commands.filter((item) => {
    const haystack = `${item.label} ${item.meta} ${item.keywords || ''} ${item.group}`.toLowerCase();
    return haystack.indexOf(q) >= 0;
  });
}

/** 运行流畅守卫阈值（用户决策 m00833：取消体积预算，只看运行流畅）。 */
export const FLUIDITY_LIMITS = {
  INP_P75_MS: 150,
  CLS: 0.05,
  LONG_TASK_MS: 50,
  MAX_CANVAS: 1,
  MAX_DPR: 2,
  MAX_WEBFONTS: 0,
  MAX_EXTERNAL_RESOURCES: 0,
};

/** p75 最近序统计；无有效样本时返回 0（不误报）。 */
export function percentile75(values) {
  const sorted = Array.isArray(values)
    ? values.filter((n) => Number.isFinite(n) && n >= 0).sort((a, b) => a - b)
    : [];
  if (!sorted.length) return 0;
  const pos = (sorted.length - 1) * 0.75;
  const lo = Math.floor(pos);
  const hi = Math.ceil(pos);
  return sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo);
}

/**
 * 汇总运行流畅采样：INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms。
 * 任一超阈值即返回 ok:false 与 violations，供主壳自动停帧与诊断。
 */
export function summarizeFluidity(samples = {}, limits = FLUIDITY_LIMITS) {
  const interactions = Array.isArray(samples.interactions) ? samples.interactions : [];
  const shifts = Array.isArray(samples.shifts) ? samples.shifts : [];
  const longTasks = Array.isArray(samples.longTasks) ? samples.longTasks : [];
  const inpP75Ms = percentile75(interactions);
  const cls = shifts.reduce((sum, n) => sum + (Number.isFinite(n) ? Number(n) : 0), 0);
  const maxLongTaskMs = longTasks.length ? Math.max(...longTasks) : 0;
  const violations = [];
  if (inpP75Ms > limits.INP_P75_MS) violations.push(`INP p75 ${inpP75Ms.toFixed(1)}ms > ${limits.INP_P75_MS}ms`);
  if (cls > limits.CLS) violations.push(`CLS ${cls.toFixed(3)} > ${limits.CLS}`);
  if (maxLongTaskMs > limits.LONG_TASK_MS) violations.push(`长任务 ${maxLongTaskMs.toFixed(1)}ms > ${limits.LONG_TASK_MS}ms`);
  return { ok: violations.length === 0, inpP75Ms, cls, maxLongTaskMs, violations };
}
