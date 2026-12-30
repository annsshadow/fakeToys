// SPDX-License-Identifier: AGPL-3.0-or-later
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {
  APP_ROUTES, PROTOCOL, VERSION, STORAGE_KEY,
  parseShellRoute, buildShellHref, buildTopLevelHref, formatFrameRoute,
  readStoredTheme, writeStoredTheme, createEnvelope, validateEnvelope,
  buildThemeSyncPayload, buildCommands, filterCommands,
  FLUIDITY_LIMITS, percentile75, summarizeFluidity,
} from '../core.mjs';
import http from 'node:http';
import { fileURLToPath } from 'node:url';
import { server, handleRequest, BACKENDS, injectThemeInit, safeResolve, findBackend, SHELL_CSP } from '../server.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));

function memoryStorage(initial = {}) {
  const map = new Map(Object.entries(initial));
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => map.set(k, String(v)),
  };
}

test('五端路由表与同源 base 契约', () => {
  assert.equal(APP_ROUTES.length, 6);
  assert.equal(APP_ROUTES.find((a) => a.id === 'oa4rust').base, '/oa4rust/');
  assert.equal(APP_ROUTES.find((a) => a.id === 'laiyipao-admin').base, '/laiyipao-admin/');
  assert.equal(APP_ROUTES.find((a) => a.id === 'augmentor').base, '/augmentor/');
  assert.equal(APP_ROUTES.find((a) => a.id === 'oa4rust-h5').mount, 'top');
  assert.equal(APP_ROUTES.find((a) => a.id === 'laiyipao-h5').mount, 'top');
});

test('六入口命名统一为目录名，与顶栏/命令面板/卡片共用 label', () => {
  assert.deepEqual(APP_ROUTES.map((a) => a.label), [
    '统一工作台', 'oa4rust', 'laiyipao-admin', 'augmentor', 'oa4rust-h5', 'laiyipao-h5',
  ]);
  assert.deepEqual(APP_ROUTES.map((a) => a.id), APP_ROUTES.map((a) => a.label).map((l, i) => (i === 0 ? 'workbench' : l)));
  assert.equal(APP_ROUTES[0].label, '统一工作台');
  for (const app of APP_ROUTES.slice(1)) assert.equal(app.label, app.id);
});
test('主壳 document.title 同步为统一工作台', () => {
  const html = fs.readFileSync(path.join(HERE, '..', 'index.html'), 'utf8');
  assert.match(html, /<title>统一 GLASS 主壳 · 统一工作台<\/title>/);
});
test('嵌入态工具条深链面包屑与顶层同源导航一致', () => {
  const oa = APP_ROUTES.find((a) => a.id === 'oa4rust');
  const game = APP_ROUTES.find((a) => a.id === 'laiyipao-admin');
  const ai = APP_ROUTES.find((a) => a.id === 'augmentor');
  assert.deepEqual(formatFrameRoute(oa, '/workbench/today'), {
    label: '今日概览', path: '/oa4rust/workbench/today',
  });
  assert.deepEqual(formatFrameRoute(game, '/wiki'), {
    label: '玩家玩法文档站', path: '/laiyipao-admin/wiki',
  });
  assert.deepEqual(formatFrameRoute(ai, '/quality'), {
    label: '质量核验', path: '/augmentor/quality',
  });
  assert.deepEqual(formatFrameRoute(oa, '/unknown/deep'), {
    label: '/unknown/deep', path: '/oa4rust/unknown/deep',
  });
  assert.deepEqual(formatFrameRoute(oa, null), { label: '/oa4rust/', path: '/oa4rust/' });
  assert.deepEqual(formatFrameRoute(oa, '//evil.example'), { label: '/oa4rust/', path: '/oa4rust/' });
  assert.equal(
    buildTopLevelHref(oa, '/workbench/today'),
    '/oa4rust/?path=%2Fworkbench%2Ftoday',
  );
});

test('嵌入态单视觉带几何与工具条收敛无 Dock 与暂停按钮', () => {
  const read = (rel) => fs.readFileSync(new URL(rel, import.meta.url), 'utf8');
  const html = read('../index.html');
  const css = read('../shell.css');
  const pct = read('../../shared-pc-theme/components/pct.css');
  const js = read('../shell.js');
  const effects = read('../../shared-pc-theme/effects/effects.css');

  assert.match(pct, /\.pct-topbar\{[^}]*height:var\(--pct-topbar-h\)/);
  assert.match(css, /\.pct-shell-main\{[^}]*min-height:calc\(100vh - var\(--pct-topbar-h\)\)/);
  assert.match(css, /\.pct-frame-shell\{[^}]*height:calc\(100vh - var\(--pct-topbar-h\) - 56px\)/);
  assert.match(css, /\.pct-frame-toolbar\{[^}]*height:44px/);
  assert.match(html, /id="pct-frame-state"[^>]*>.*id="pct-frame-state-text"/);
  assert.match(js, /formatFrameRoute\(app, initialPath\)/);
  assert.match(js, /document\.body\.dataset\.pctFrameActive = 'true'/);
  assert.doesNotMatch(html, /id="pct-dock"|id="pct-pause-toggle"|id="pct-pause-btn"|data-set-scene|data-set-mode/);
  assert.doesNotMatch(css, /\.pct-dock/);
  assert.doesNotMatch(js, /pct-pause-btn|pct-pause-toggle|data-set-scene|data-set-mode/);

  const toolbar = html.match(/<div class="pct-frame-toolbar"[^>]*>([\s\S]*?)<\/div>\s*<div class="pct-frame-viewport"/);
  assert.ok(toolbar, '工具条区域可定位');
  const ids = [...toolbar[1].matchAll(/\bid="([^"]+)"/g)].map((m) => m[1]);
  assert.deepEqual(ids, [
    'pct-frame-title', 'pct-frame-route', 'pct-frame-state',
    'pct-frame-state-text', 'pct-frame-retry', 'pct-frame-open',
  ]);
  assert.doesNotMatch(toolbar[1], /强度|材质|降级|档位|pct-dock|data-pct-/);

  // 场景按导航自动切换，View Transition 圆形扩散联动 --pct-aurora-boost
  assert.match(js, /function switchScene\(scene, origin\)/);
  assert.match(js, /document\.startViewTransition\(commit\)/);
  assert.match(js, /app\.scene !== state\.scene/);
  assert.match(css, /::view-transition-new\(root\)\{animation:pct-vt-reveal/);
  assert.match(css, /@keyframes pct-vt-reveal/);
  assert.match(css, /prefers-reduced-motion:reduce/);
  assert.match(effects, /--pct-aurora-boost/);

  // 氛围 Canvas 由共享包 loader 唯一托管，主壳只调用 loadPctFx / setPctFxPaused
  assert.equal((html.match(/<canvas\b/g) || []).length, 1);
  assert.match(html, /<canvas id="pct-atmos" class="pct-atmos"/);
  assert.match(js, /import \{ loadPctFx, setPctFxPaused \}/);
  assert.match(js, /setPctFxPaused\(true\)/);
});

test('主壳路由与深链解析拒绝开放重定向', () => {
  const parsed = parseShellRoute('/apps/oa4rust', '?path=%2Fworkbench%2Ftoday');
  assert.equal(parsed.app.id, 'oa4rust');
  assert.equal(parsed.initialPath, '/workbench/today');
  assert.equal(parseShellRoute('/apps/augmentor', '?path=//evil.example').initialPath, null);
  assert.equal(parseShellRoute('/unknown-route').app.id, 'workbench');
  assert.equal(buildShellHref('laiyipao-admin', '/wiki'), '/apps/laiyipao-admin?path=%2Fwiki');
  assert.equal(buildTopLevelHref(APP_ROUTES.find((a) => a.id === 'oa4rust-h5'), '/pages/index'),
    '/oa4rust-h5/?path=%2Fpages%2Findex');
  // 子路径部署（测试服 /pct-shell/）：解析与生成都保留 base，刷新/深链不再落回工作台或 404。
  assert.equal(parseShellRoute('/pct-shell/', '', '/pct-shell/').app.id, 'workbench');
  assert.equal(parseShellRoute('/pct-shell/apps/oa4rust', '', '/pct-shell/').app.id, 'oa4rust');
  assert.equal(parseShellRoute('/pct-shell/apps/augmentor', '?path=%2Fdata', '/pct-shell/').initialPath, '/data');
  assert.equal(parseShellRoute('/apps/oa4rust', '', '/pct-shell/').app.id, 'workbench');
  assert.equal(buildShellHref('workbench', null, '/pct-shell/'), '/pct-shell/');
  assert.equal(buildShellHref('oa4rust', '/workbench/today', '/pct-shell/'),
    '/pct-shell/apps/oa4rust?path=%2Fworkbench%2Ftoday');
  assert.equal(buildShellHref('laiyipao-admin', '/wiki', '/pct-shell'), '/pct-shell/apps/laiyipao-admin?path=%2Fwiki');
});

test('主题权威精简三字段且忽略历史档位键', () => {
  const storage = memoryStorage({
    [STORAGE_KEY]: JSON.stringify({ theme: 'light', scene: 'ai', paused: true, tier: 'FULL', degrade: 'auto' }),
  });
  assert.deepEqual(readStoredTheme(storage), { theme: 'light', scene: 'ai', paused: true });
  const saved = writeStoredTheme(storage, { theme: 'dark', scene: 'game', paused: false, tier: 'LITE' });
  assert.deepEqual(saved, { theme: 'dark', scene: 'game', paused: false });
  assert.deepEqual(Object.keys(JSON.parse(storage.getItem(STORAGE_KEY))), ['theme', 'scene', 'paused']);
  assert.deepEqual(readStoredTheme(memoryStorage({ [STORAGE_KEY]: '{bad json' })),
    { theme: 'dark', scene: 'oa', paused: false });
});

test('postMessage 信封严格校验 origin/source/协议/去重', () => {
  const source = { postMessage() {} };
  const seen = new Set();
  const envelope = createEnvelope('pct:theme-sync', { theme: 'light', scene: 'inherit', paused: false });
  assert.equal(envelope.protocol, PROTOCOL);
  assert.equal(envelope.version, VERSION);
  const base = { origin: 'http://127.0.0.1:5170', expectedOrigin: 'http://127.0.0.1:5170', source, expectedSource: source, seen };
  assert.equal(validateEnvelope(envelope, base).ok, true);
  assert.equal(validateEnvelope(envelope, base).reason, 'duplicate');
  assert.equal(validateEnvelope(envelope, { ...base, seen: new Set(), origin: 'https://evil.example' }).reason, 'origin');
  assert.equal(validateEnvelope(envelope, { ...base, seen: new Set(), source: {} }).reason, 'source');
  assert.equal(validateEnvelope({ ...envelope, protocol: 'other' }, { ...base, seen: new Set() }).reason, 'protocol');
  assert.equal(validateEnvelope({ ...envelope, version: 2 }, { ...base, seen: new Set() }).reason, 'protocol');
  assert.equal(validateEnvelope({ ...envelope, type: 'pct:evil' }, { ...base, seen: new Set() }).reason, 'type');
});

test('主题同步握手负载 scene=inherit 且深链安全', () => {
  const state = { theme: 'light', scene: 'game', paused: true };
  assert.deepEqual(buildThemeSyncPayload(state, '/wiki'),
    { theme: 'light', scene: 'inherit', paused: true, initialPath: '/wiki' });
  assert.equal('initialPath' in buildThemeSyncPayload(state, '//evil'), false);
});

test('命令目录覆盖五端与深链，主题命令随状态变化', () => {
  const dark = buildCommands({ state: { theme: 'dark', scene: 'oa', paused: false }, activeAppId: 'workbench' });
  const light = buildCommands({ state: { theme: 'light', scene: 'oa', paused: false }, activeAppId: 'workbench' });
  assert.equal(dark.filter((c) => c.action === 'navigate-app').length, 5);
  assert.ok(dark.some((c) => c.action === 'navigate-path' && c.value.path === '/approval/todo'));
  assert.equal(dark.find((c) => c.action === 'toggle-theme').label, '切换到亮色主题');
  assert.equal(light.find((c) => c.action === 'toggle-theme').label, '切换到暗色主题');
  assert.equal(filterCommands(dark, 'augment').some((c) => c.value === 'augmentor'), true);
  assert.equal(filterCommands(dark, 'quality').some((c) => c.value && c.value.path === '/quality'), true);
});

test('主题注入幂等且静态路径不可越界', () => {
  const html = '<html><head></head><body></body></html>';
  const once = injectThemeInit(html);
  assert.ok(once.includes('/shared-pc-theme/theme-init.js'));
  assert.equal(injectThemeInit(once), once);
  const root = process.cwd();
  assert.equal(safeResolve(root, '/shell.js'), path.join(root, 'shell.js'));
  assert.equal(safeResolve(root, '/../../etc/passwd'), null);
});

test('后端匹配前缀与 API 代理前缀', () => {
  assert.equal(findBackend('/oa4rust/assets/app.js').id, 'oa4rust');
  assert.equal(findBackend('/oa4rust-api/auth/login').id, 'oa4rust');
  assert.equal(findBackend('/laiyipao-admin/').id, 'laiyipao-admin');
  assert.equal(findBackend('/augmentor/dashboard').id, 'augmentor');
  assert.equal(findBackend('/shell.js'), null);
});

test('主壳 HTTP 服务返回严格 CSP 与共享主题资源', async (t) => {
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const port = server.address().port;
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const origin = `http://127.0.0.1:${port}`;

  const home = await fetch(origin + '/');
  assert.equal(home.status, 200);
  assert.equal(home.headers.get('content-security-policy'), SHELL_CSP);
  assert.match(await home.text(), /统一 GLASS 主壳/);

  const deep = await fetch(origin + '/apps/augmentor');
  assert.equal(deep.status, 200);
  const deepHtml = await deep.text();
  assert.match(deepHtml, /src="\/shell\.js"/);
  assert.match(deepHtml, /href="\/shell\.css"/);
  assert.doesNotMatch(deepHtml, /\.\/shell\./);

  const css = await fetch(origin + '/shared-pc-theme/tokens/tokens.css');
  assert.equal(css.status, 200);
  assert.match(await css.text(), /--pct-bg/);

  const js = await fetch(origin + '/shell.js');
  assert.equal(js.status, 200);
  assert.match(js.headers.get('content-type'), /javascript/);

  const health = await fetch(origin + '/health');
  assert.equal(health.status, 200);
  const body = await health.json();
  assert.equal(body.protocol, 'pct-shell');
  assert.equal(body.version, 1);

  const missing = await fetch(origin + '/no-such-file');
  assert.equal(missing.status, 404);
});

test('子应用不可用时返回同源错误兜底页', async (t) => {
  const missingDist = path.join(HERE, '..', 'tmp', 'no-such-dist');
  const offline = http.createServer((req, res) => handleRequest(req, res, {
    backends: BACKENDS.map((b) => ({ ...b, dist: missingDist, target: 'http://127.0.0.1:1' })),
  }));
  await new Promise((resolve) => offline.listen(0, '127.0.0.1', resolve));
  const port = offline.address().port;
  t.after(() => new Promise((resolve) => offline.close(resolve)));
  const resp = await fetch(`http://127.0.0.1:${port}/apps/oa4rust`);
  const direct = await fetch(`http://127.0.0.1:${port}/oa4rust/`);
  assert.equal(direct.status, 502);
  assert.equal(direct.headers.get('content-security-policy'), "frame-ancestors 'self'");
  const html = await direct.text();
  assert.match(html, /oa4rust 暂不可用/);
  assert.match(html, /返回统一主壳工作台/);
  assert.equal(resp.status, 200);
});

test('运行流畅守卫阈值与 p75 汇总（m00833：取消体积预算，只看运行流畅）', () => {
  assert.deepEqual(FLUIDITY_LIMITS, {
    INP_P75_MS: 150,
    CLS: 0.05,
    LONG_TASK_MS: 50,
    MAX_CANVAS: 1,
    MAX_DPR: 2,
    MAX_WEBFONTS: 0,
    MAX_EXTERNAL_RESOURCES: 0,
  });
  assert.equal(percentile75([]), 0);
  assert.equal(percentile75([10, 20, 30, 40]), 32.5);
  const good = summarizeFluidity({
    interactions: [20, 40, 60, 80, 100, 120, 140, 150],
    shifts: [0.01, 0.02],
    longTasks: [12, 50],
  });
  assert.equal(good.ok, true);
  assert.deepEqual(good.violations, []);
  assert.equal(good.cls, 0.03);
  assert.equal(good.maxLongTaskMs, 50);

  const badInp = summarizeFluidity({ interactions: [160, 180, 200], shifts: [], longTasks: [] });
  assert.equal(badInp.ok, false);
  assert.match(badInp.violations[0], /INP p75/);

  const badCls = summarizeFluidity({ interactions: [], shifts: [0.03, 0.04], longTasks: [] });
  assert.equal(badCls.ok, false);
  assert.match(badCls.violations[0], /CLS/);

  const badTask = summarizeFluidity({ interactions: [], shifts: [], longTasks: [51] });
  assert.equal(badTask.ok, false);
  assert.match(badTask.violations[0], /长任务/);
});
