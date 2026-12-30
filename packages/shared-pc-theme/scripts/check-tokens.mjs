// SPDX-License-Identifier: AGPL-3.0-or-later
/** 令牌一致性自检：JSON ↔ CSS ↔ v4 预览基线 ↔ H5 子集 ↔ 适配器只读引用。 */
import fs from 'node:fs';
import path from 'node:path';
import { data, SCENE_SLOTS, validate, render } from './generate-tokens.mjs';
import { minifyCss } from './build-css.mjs';
import { root, normalize, cssBlocks, parseDecls, walk } from './lib.mjs';
import { spawnSync } from 'node:child_process';

const failures = [];
const fail = msg => failures.push(msg);

// 1. generate-tokens.mjs 内置校验（149 基线、暗亮对应、场景槽位、var 引用）
validate();

// 2. tokens.css 与 tokens.h5.css 与 JSON 生成结果严格一致
const canon = v => normalize(String(v)).replace(/\s+/g, ' ').trim().replace(/\s*([,():])\s*/g, '$1');

for (const [rel, h5] of [['tokens/tokens.css', false], ['tokens/tokens.h5.css', true]]) {
  const expected = minifyCss(render(data.groups, { h5 }));
  const actual = fs.readFileSync(path.join(root, rel), 'utf8');
  if (canon(actual) !== canon(expected)) {
    fail(`${rel} 与 tokens.json 生成结果不一致，请运行 node scripts/generate-tokens.mjs`);
  }
}

// 3. 暗亮语义键一一对应、6 组场景槽位完整、占位键已规范化
const byId = Object.fromEntries(data.groups.map(g => [g.id, g.props]));
const darkKeys = Object.keys(byId['semantic.dark']).sort();
const lightKeys = Object.keys(byId['semantic.light']).sort();
if (JSON.stringify(darkKeys) !== JSON.stringify(lightKeys)) fail('semantic.dark / semantic.light 键集合不一致');
for (const g of data.groups.filter(g => g.role === 'scene')) {
  const keys = Object.keys(g.props).sort();
  if (JSON.stringify(keys) !== JSON.stringify([...SCENE_SLOTS].sort())) fail(`${g.id} 槽位不完整`);
}
const css = normalize(fs.readFileSync(path.join(root, 'tokens/tokens.css'), 'utf8'));
const placed = {};
for (const block of cssBlocks(css)) {
  Object.assign(placed, parseDecls(block.body));
}
const allJson = Object.assign({}, ...data.groups.map(g => g.props));
for (const [k, v] of Object.entries(allJson)) {
  if (!(k in placed)) fail(`tokens.json 中的 ${k} 未出现在 tokens.css`);
  else if (canon(placed[k]) !== canon(v)) fail(`${k} 值不一致: JSON=${v} CSS=${placed[k]}`);
}
for (const [k, v] of Object.entries(placed)) {
  if (!k.startsWith('--pct-')) continue;
  if (!(k in allJson)) fail(`tokens.css 中的 ${k} 未出现在 tokens.json`);
  for (const m of String(v).matchAll(/var\((--[a-z0-9-]+)\)/g)) {
    if (!(m[1] in placed)) fail(`${k} 引用未定义变量 ${m[1]}`);
  }
}
if (/\{\{SECRET_/.test(css)) fail('tokens.css 仍含未规范化占位符');

// 4. H5 子集严格是 tokens.css 的值子集
const h5 = normalize(fs.readFileSync(path.join(root, 'tokens/tokens.h5.css'), 'utf8'));
const full = normalize(fs.readFileSync(path.join(root, 'tokens/tokens.css'), 'utf8'));
const fullMap = {};
for (const b of cssBlocks(full)) {
  for (const [prop, value] of Object.entries(parseDecls(b.body))) fullMap[`${b.selector}::${prop}`] = value;
}
for (const b of cssBlocks(h5)) {
  for (const [prop, value] of Object.entries(parseDecls(b.body))) {
    const key = `${b.selector}::${prop}`;
    if (canon(fullMap[key]) !== canon(value)) fail(`H5 子集 ${key} 与全量令牌不一致`);
  }
}

// 5. 适配器只读 --pct-*，不声明业务真源变量
for (const rel of walk(path.join(root, 'adapters'), ['.css'])) {
  const src = normalize(fs.readFileSync(path.join(root, rel), 'utf8'));
  for (const b of cssBlocks(src)) {
    for (const [prop, value] of Object.entries(parseDecls(b.body))) {
      if (!prop.startsWith('--pct-')) fail(`${rel} 声明了非 --pct-* 变量 ${prop}`);
      // 右侧 var(--业务真源) 为只读反向别名，符合“业务变量只读真源”契约
    }
  }
}

// 5b. 公共层与按需特效层引用的 --pct-* 均已在令牌基线定义；.pct-ui 反向别名右值纯 var(--pct-*)
const layerFiles = [
  ...walk(path.join(root, 'src'), ['.css']),
  ...['effects/effects.css', 'effects/pc-glass.css', 'components/pct.css', 'fx/pct-fx.css', 'fx/pct-ui.css'],
  'fx/pct-h5-fx.css',
];
const registered = new Set();
for (const rel of layerFiles) {
  const src = normalize(fs.readFileSync(path.join(root, rel), 'utf8'));
  for (const m of src.matchAll(/@property\s+(--pct-[a-z0-9-]+)/g)) registered.add(m[1]);
}
for (const rel of layerFiles) {
  const src = normalize(fs.readFileSync(path.join(root, rel), 'utf8'));
  const local = new Set();
  for (const b of cssBlocks(src)) for (const prop of Object.keys(parseDecls(b.body))) {
    if (prop.startsWith('--pct-')) local.add(prop);
  }
  // @property 注册的动画驱动变量（如 --pct-angle / --pct-progress）属于本文件本地定义
  for (const m of src.matchAll(/@property\s+(--pct-[a-z0-9-]+)/g)) local.add(m[1]);
  for (const m of src.matchAll(/var\((--pct-[a-z0-9-]+)(\s*,[^)]+)?\)/g)) {
    // 带兜底值的 var() 允许作为渐进增强旋钮；令牌基线保持不变
    if (m[2] !== undefined) continue;
    if (!(m[1] in placed) && !local.has(m[1]) && !registered.has(m[1])) fail(`${rel} 引用未定义令牌 ${m[1]}`);
  }
  if (rel === 'src/ui.css' || rel === 'fx/pct-ui.css') {
    for (const b of cssBlocks(src)) {
      if (b.selector.trim() !== '.pct-ui') continue;
      for (const [prop, value] of Object.entries(parseDecls(b.body))) {
        if (prop.startsWith('--pct-')) continue;
        if (!/^--(el|n|ant)-[a-z0-9-]+$/.test(prop) || !/^var\(--pct-[a-z0-9-]+\)$/.test(value)) {
          fail(`${rel} 反向别名 ${prop} 非纯 var(--pct-*): ${value}`);
        }
      }
    }
  }
}

// 6. 交付 CSS 构建产物与源码一致
const build = spawnSync(process.execPath, [path.join(root, 'scripts/build-css.mjs'), '--check'], { encoding: 'utf8', cwd: root });
if (build.status !== 0) fail(`构建产物与源码不同步：${(build.stdout + build.stderr).trim()}`);

const h5Count = cssBlocks(h5).reduce((n, b) => n + Object.keys(parseDecls(b.body)).filter(k => k.startsWith('--pct-')).length, 0);
console.log(`令牌一致性自检：${Object.keys(placed).length} 个唯一 --pct-* 键，暗亮各 ${darkKeys.length} 键，6 场景 × ${SCENE_SLOTS.length} 槽位，H5 子集 ${h5Count} 键`);
if (failures.length) {
  console.error('失败：');
  for (const f of failures) console.error('  - ' + f);
  process.exit(1);
}
console.log('通过：JSON / CSS / v4 预览基线 / H5 子集 / 适配器引用完全一致。');
