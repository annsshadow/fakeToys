// SPDX-License-Identifier: AGPL-3.0-or-later
/** 公共层选择器白名单 + 零依赖/自动兜底/材质档位红线自检。 */
import fs from 'node:fs';
import path from 'node:path';
import { root, stripComments, walk, cssBlocks, parseDecls } from './lib.mjs';

const failures = [];
const fail = (file, msg) => failures.push(`${file}: ${msg}`);
const pkg = path.join(root);
const cssFiles = walk(pkg, ['.css']);
const jsFiles = walk(pkg, ['.js', '.mjs', '.ts']);
const ADAPTER = /^adapters\//;
const TOKEN_CSS = /^tokens\/tokens(\.h5)?\.css$/;
const ALIAS_CSS = /^(fx\/pct-ui(\.min)?|src\/ui)\.css$/;
const ALLOWED_IMPORTANT = /@supports not|prefers-reduced-transparency|prefers-reduced-motion|data-pct-paused/;

for (const rel of cssFiles) {
  const src = stripComments(fs.readFileSync(path.join(root, rel), 'utf8'));
  const normalized = src.replace(/\{\{SECRET_[a-z0-9]+\}\}/g, '--pct-dur-instant');
  const isAdapter = ADAPTER.test(rel);

  // 1. 禁止材质档位/降级档位属性与 rpx
  for (const banned of [
    'data-pct-tier', 'data-pct-material', 'data-pct-motion', 'data-pct-degrade',
    'data-pct-smooth', 'data-pct-richer', 'data-pct-full', 'data-pct-instant',
    'rpx', '!important-placeholder',
  ]) {
    if (normalized.includes(banned)) fail(rel, `禁止出现 ${banned}`);
  }
  if (/\brpx\b/.test(normalized)) fail(rel, '禁止使用 rpx 单位');
  if (/\*\s*\{/.test(normalized)) fail(rel, '禁止全局通配选择器 *');

  // 2. 自动兜底与暂停总闸之外禁止 !important
  for (const block of cssBlocks(normalized)) {
    const ctx = block.atRules.concat(block.selector).join(' ');
    if (block.body.includes('!important') && !ALLOWED_IMPORTANT.test(ctx)) {
      fail(rel, `!important 仅允许自动兜底或暂停总闸，出现在 ${block.selector}`);
    }
  }

  // 3. 公共层选择器白名单：非令牌 CSS 必须带 .pct- 前缀（或 :root[data-pct-theme*] 仅声明 --pct-*）
  for (const block of cssBlocks(normalized)) {
    if (block.atRules.some(r => r.startsWith('@keyframes'))) continue;
    const sels = block.selector.split(',').map(s => s.trim()).filter(Boolean);
    for (const sel of sels) {
      if (TOKEN_CSS.test(rel)) {
        if (!sel.startsWith(':root') && !sel.startsWith('@')) fail(rel, `令牌 CSS 选择器越界: ${sel}`);
      } else if (isAdapter) {
        if (!sel.startsWith(':root[data-pct-theme')) fail(rel, `适配器仅允许 :root[data-pct-theme] 作用域: ${sel}`);
      } else {
        const decls = parseDecls(block.body);
        const rootVarOnly = sel.startsWith(':root[data-pct-theme') &&
          Object.keys(decls).every(prop => prop.startsWith('--pct-'));
        if (!sel.includes('.pct-') && !rootVarOnly && !sel.startsWith('body:has(.pct-h5-topbar)')) {
          fail(rel, `公共层选择器缺少 .pct- 前缀: ${sel}`);
        }
      }
    }
    // 4. 自定义属性声明：公共层只允许 --pct-*，令牌 CSS 允许 color-scheme 与占位键
    const decls = parseDecls(block.body);
    for (const prop of Object.keys(decls)) {
      if (!prop.startsWith('--')) continue;
      if (prop.startsWith('--pct-')) continue;
      if (TOKEN_CSS.test(rel) && (prop === 'color-scheme' || /^--pct-dur-instant$/.test(prop))) continue;
      // .pct-ui 反向别名：仅允许 --el-/--n-/--ant- 且右值必须是纯 var(--pct-*)，不覆盖业务真源
      if (ALIAS_CSS.test(rel) && block.selector.trim() === '.pct-ui' &&
          /^--(el|n|ant)-[a-z0-9-]+$/.test(prop) && /^var\(--pct-[a-z0-9-]+\)$/.test(decls[prop])) continue;
      fail(rel, `禁止声明非 --pct-* 变量: ${prop}`);
    }
    if (isAdapter) {
      for (const prop of Object.keys(decls)) {
        if (prop.startsWith('--') && !prop.startsWith('--pct-')) fail(rel, `适配器禁止写业务变量: ${prop}`);
      }
    }
  }

  // 5. keyframes 统一 pct- 前缀
  for (const m of normalized.matchAll(/@keyframes\s+([^\s{]+)/g)) {
    if (!m[1].startsWith('pct-')) fail(rel, `keyframes 缺少 pct- 前缀: ${m[1]}`);
  }

  // 5b. 统一构件与特效皮肤禁硬编码色值（色板全部来自 --pct-* 令牌）
  const TOKENIZED_CSS = /^(src\/(ui|fx|components\/pct)\.css|(fx\/pct-(fx|ui)|components\/pct)\.css)$/;
  if (TOKENIZED_CSS.test(rel) && /#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(/.test(normalized)) {
    fail(rel, '统一构件与特效皮肤禁止硬编码色值，须使用 --pct-* 令牌');
  }

  // 6. H5 子集禁止 PC 专属效果与高级 CSS
  if (rel === 'tokens/tokens.h5.css') {
    for (const banned of ['--pct-glass-', '--pct-gradient-', '--pct-aurora-blobs', '--pct-glow-accent', 'backdrop-filter', 'color-mix', '@property', 'mask-image', 'clip-path', 'view-transition', 'canvas']) {
      if (normalized.includes(banned)) fail(rel, `H5 子集禁止 ${banned}`);
    }
  }
}

// 7. JS/TS 只允许 --pct-* 变量写入，禁止现代语法（ES2020）与外链资源
for (const rel of jsFiles.filter(f => !f.startsWith('scripts/'))) {
  const src = stripComments(fs.readFileSync(path.join(root, rel), 'utf8'));
  for (const banned of ['data-pct-tier', 'data-pct-material', 'data-pct-motion', 'data-pct-degrade', '??=', '||=', '&&=', 'Object.hasOwn', 'structuredClone', 'replaceAll(']) {
    if (src.includes(banned)) fail(rel, `禁止 ${banned}`);
  }
  if (ADAPTER.test(rel)) {
    for (const m of src.matchAll(/setProperty\(\s*['"]([^'"]+)['"]/g)) {
      if (!m[1].startsWith('--pct-')) fail(rel, `适配器只允许写 --pct-*，实际: ${m[1]}`);
    }
    for (const prop of ['--lyp-', '--el-', '--canvas', '--surface', '--ink', '--brand', '--color-', '--ant-', '--ai-']) {
      if (src.includes(prop) && !src.includes(`'${prop}`)) {
        // 允许只读备注与类型名，禁止作为写入键
        if (new RegExp(`setProperty\\(\\s*['"]${prop.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`).test(src)) fail(rel, `禁止写业务变量 ${prop}`);
      }
    }
  }
  if (/https?:\/\//.test(src)) fail(rel, '禁止外链资源');
  if (/\b(three|WebGLRenderer)\b/.test(src)) fail(rel, '禁止 WebGL/three');
  const FX_CANVAS = /^fx\/(atmos|loader|h5)\.js$/;
  if (/getContext\(\s*['"]2d|createElement\(\s*['"]canvas/.test(src) && !FX_CANVAS.test(rel)) {
    fail(rel, '禁止 canvas');
  }
  // 满档特效 Canvas 性能与自动停帧门禁：仅单文档 1 个 canvas、DPR≤2、粒子上限、
  // 减动效/隐藏/离屏/暂停停帧、色板全部取自 --pct-* 令牌。
  if (rel === 'fx/atmos.js') {
    for (const [name, re] of [
      ['MAX_DPR = 2', /MAX_DPR\s*=\s*2\b/],
      ['MAX_PARTICLES_PC = 68', /MAX_PARTICLES_PC\s*=\s*68\b/],
      ['MAX_PARTICLES_H5 = 36', /MAX_PARTICLES_H5\s*=\s*36\b/],
      ['data-pct-paused', /data-pct-paused/],
      ['prefers-reduced-motion', /prefers-reduced-motion/],
      ['visibilitychange', /visibilitychange/],
      ['IntersectionObserver', /IntersectionObserver/],
      ['getPropertyValue', /getPropertyValue/],
    ]) {
      if (!re.test(src)) fail(rel, `满档 Canvas 门禁缺少 ${name}`);
    }
  }
}

// 8. 公共样式不得出现裸元素/ID 选择器（允许 :root、::before/after、@keyframes 内部）
const PUBLIC_CSS = ['effects/pc-glass.css', 'effects/effects.css', 'components/pct.css', 'fx/pct-fx.css', 'fx/pct-ui.css'];
for (const rel of PUBLIC_CSS) {
  const css = stripComments(fs.readFileSync(path.join(root, rel), 'utf8'));
  for (const block of cssBlocks(css)) {
    if (block.atRules.some(r => r.startsWith('@keyframes'))) continue;
    for (const sel of block.selector.split(',').map(s => s.trim()).filter(Boolean)) {
      if (/^#[a-zA-Z]/.test(sel)) fail(rel, `禁止 ID 选择器: ${sel}`);
    }
  }
}

console.log(`公共层选择器白名单自检：扫描 ${cssFiles.length} 个 CSS、${jsFiles.length} 个 JS/TS`);
if (failures.length) {
  console.error('失败：');
  for (const f of failures) console.error('  - ' + f);
  process.exit(1);
}
console.log('通过：仅 --pct-* 变量、.pct-* 作用域、自动兜底 !important、H5 安全子集、零依赖 ES2020。');
