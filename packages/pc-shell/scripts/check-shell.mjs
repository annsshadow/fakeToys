// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 主壳静态门禁：纯 GLASS 视觉红线、零内联脚本/外链、单 Canvas、协议与同源约束、
 * 零 webfont 与 IntersectionObserver + PerformanceObserver 运行流畅守卫（m00833）。
 * 用法：node scripts/check-shell.mjs
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { APP_ROUTES, STORAGE_KEY, PROTOCOL, VERSION, FLUIDITY_LIMITS } from '../core.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SHELL = path.resolve(HERE, '..');
const REPO = path.resolve(SHELL, '../..');
const failures = [];
const checks = [];

function check(name, ok, detail = '') {
  checks.push({ name, ok });
  if (!ok) failures.push(`${name}${detail ? `: ${detail}` : ''}`);
}

function read(rel) {
  return fs.readFileSync(path.join(SHELL, rel), 'utf8');
}

const html = read('index.html');
const css = read('shell.css');
const js = read('shell.js');
const core = read('core.mjs');
const server = read('server.mjs');
const loader = fs.readFileSync(path.join(REPO, 'packages/shared-pc-theme/fx/loader.js'), 'utf8');
const atmos = fs.readFileSync(path.join(REPO, 'packages/shared-pc-theme/fx/atmos.js'), 'utf8');
const effects = fs.readFileSync(path.join(REPO, 'packages/shared-pc-theme/effects/effects.css'), 'utf8');

const inlineScript = /<script(?![^>]*\bsrc=)[^>]*>[\s\S]*?<\/script>/i;
check('无内联脚本', !inlineScript.test(html), 'index.html 仅允许 <script type="module" src="/shell.js">');
check('深链使用根相对静态资源', html.includes('src="/shell.js"') && html.includes('href="/shell.css"')
  && !/\.\/shell\./.test(html));
check('无外链资源', !/(?:src|href)=["']https?:\/\//i.test(html), '不得引用 CDN / 外部字体');
check('零 webfont / 零外链字体', !/@font-face|@import\s+url\(|fonts\.googleapis|fonts\.gstatic/i.test(html + css)
  && FLUIDITY_LIMITS.MAX_WEBFONTS === 0 && FLUIDITY_LIMITS.MAX_EXTERNAL_RESOURCES === 0);
check('共享主题四层样式接入', [
  '/shared-pc-theme/tokens/tokens.css',
  '/shared-pc-theme/effects/pc-glass.css',
  '/shared-pc-theme/effects/effects.css',
  '/shared-pc-theme/components/pct.css',
].every((href) => html.includes(href)));
check('主壳 CSP script-src self', /script-src 'self'/.test(server) && /frame-ancestors 'self'/.test(server));
check('无用户可见档位/材质/降级选项', !/(档位|材质|降级|FULL\s*档|LITE\s*档|ECO\s*档|data-pct-tier|data-pct-material|data-pct-degrade)/i.test(html + css + js));
check('CSS 零 !important', !/!important/.test(css));
check('CSS 零硬编码色值', !/#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(/.test(css));
check('CSS 类名统一 .pct- 前缀', (() => {
  const classes = new Set();
  for (const match of css.matchAll(/\.([a-zA-Z][\w-]*)/g)) classes.add(match[1]);
  return Array.from(classes).every((name) => name.startsWith('pct-'));
})());
check('单 Canvas 且 DPR<=2（共享包 loader 管理）', (html.match(/<canvas\b/g) || []).length === 1
  && html.includes('id="pct-atmos"') && /class="pct-atmos"/.test(html)
  && !/getContext\(['"]2d['"]\)/.test(js)
  && /MAX_DPR = 2/.test(atmos) && /Math\.min\([\s\S]{0,120}MAX_DPR\)/.test(atmos)
  && /createPctAtmos/.test(loader));
check('暂停/隐藏/reduce-motion 停帧', /!disposed && !reduced && !isPaused\(\) && !doc\.hidden && onScreen/.test(atmos)
  && /data-pct-paused/.test(atmos) && /prefers-reduced-motion/.test(atmos)
  && /setPctFxPaused\(true\)/.test(js)
  && /String\(event\.key\)\.toLowerCase\(\) === 'p'/.test(js));
check('Canvas 离屏即停（IntersectionObserver）', /new IntersectionObserver\(/.test(atmos)
  && /onScreen = entry\.isIntersecting/.test(atmos)
  && /!doc\.hidden && onScreen/.test(atmos));
check('无底部 Dock 与暂停按钮', !/id="pct-dock"/.test(html) && !/\.pct-dock/.test(css + js)
  && !/pct-pause-toggle|pct-pause-btn/.test(html + css + js)
  && !/data-set-scene|data-set-mode/.test(html + js));
check('场景切换 View Transition 圆形扩散', /document\.startViewTransition\(commit\)/.test(js)
  && /--pct-vt-x/.test(js) && /--pct-vt-y/.test(js)
  && /::view-transition-new\(root\)\{animation:pct-vt-reveal/.test(css)
  && /clip-path:circle\(/.test(css)
  && /prefers-reduced-motion:reduce/.test(css)
  && /--pct-aurora-boost/.test(effects)
  && /!SCENES\.includes\(scene\)/.test(js));
check('运行时流畅守卫（PerformanceObserver: INP/CLS/长任务）', /new PerformanceObserver\(/.test(js)
  && /type: 'longtask'/.test(js) && /type: 'layout-shift'/.test(js) && /type: 'event'/.test(js)
  && /summarizeFluidity\(samples\)/.test(js)
  && FLUIDITY_LIMITS.INP_P75_MS === 150 && FLUIDITY_LIMITS.CLS === 0.05
  && FLUIDITY_LIMITS.LONG_TASK_MS === 50 && FLUIDITY_LIMITS.MAX_DPR === 2
  && FLUIDITY_LIMITS.MAX_CANVAS === 1);
check('主题存储仅三字段', STORAGE_KEY === 'pct-theme' && /theme: THEMES\.indexOf/.test(core)
  && /scene: SCENES\.indexOf/.test(core) && /paused: state\.paused === true/.test(core));
check('协议版本 pct-shell v1', PROTOCOL === 'pct-shell' && VERSION === 1);
check('不存在跨域 postMessage 通配目标', !/postMessage\([^,]+,\s*['"]\*['"]\)/.test(js));
check('消息来源严格校验', /event\.origin,\s*expectedOrigin:\s*window\.location\.origin/.test(js)
  && /expectedSource:\s*els\.frame\.contentWindow/.test(js));
check('六入口命名统一为目录名', JSON.stringify(APP_ROUTES.map((a) => a.label))
  === JSON.stringify(['统一工作台', 'oa4rust', 'laiyipao-admin', 'augmentor', 'oa4rust-h5', 'laiyipao-h5'])
  && APP_ROUTES.slice(1).every((a) => a.label === a.id));
check('五端路由表完整', ['/', '/apps/oa4rust', '/apps/laiyipao-admin', '/apps/augmentor',
  '/apps/oa4rust-h5', '/apps/laiyipao-h5'].every((route) => APP_ROUTES.some((app) => app.route === route)));
check('三 PC 子应用保留既有 base', APP_ROUTES.find((a) => a.id === 'oa4rust').base === '/oa4rust/'
  && APP_ROUTES.find((a) => a.id === 'laiyipao-admin').base === '/laiyipao-admin/'
  && APP_ROUTES.find((a) => a.id === 'augmentor').base === '/augmentor/');
check('嵌入被拒自动退化为顶层同源导航', /function isFrameEmbeddingBlocked/.test(js)
  && /function fallbackToTopLevel/.test(js)
  && /window\.location\.replace\(href\)/.test(js)
  && /buildTopLevelHref\(activeApp, initialPath\)/.test(js)
  && /lower === 'x-frame-options'/.test(server)
  && !/['"]x-frame-options['"]\s*:\s*['"]DENY['"]/i.test(server));
check('共享主题包存在', fs.existsSync(path.join(REPO, 'packages/shared-pc-theme/tokens/tokens.css'))
  && fs.existsSync(path.join(REPO, 'packages/shared-pc-theme/index.mjs')));

for (const item of checks) {
  console.log(`${item.ok ? 'PASS' : 'FAIL'}  ${item.name}`);
}
if (failures.length) {
  console.error(`\n${failures.length} 项未通过`);
  process.exit(1);
}
console.log(`\n全部 ${checks.length} 项静态门禁通过`);
