// SPDX-License-Identifier: AGPL-3.0-or-later
/** WCAG 对比度自检：正文/次要/三级 ≥4.5:1，控件边界 ≥3:1（含玻璃半透明最坏背景合成）。 */
import { data } from './generate-tokens.mjs';
import { parseColor, composite, contrast } from './lib.mjs';

const byId = Object.fromEntries(data.groups.map(g => [g.id, g.props]));
const dark = byId['semantic.dark'];
const light = byId['semantic.light'];
const scenes = Object.fromEntries(data.groups.filter(g => g.role === 'scene').map(g => [g.id.replace(/^scene\./, ''), g.props]));
const failures = [];
const rows = [];

function rgb(tokenColor) {
  const c = parseColor(tokenColor);
  if (!c) throw new Error(`无法解析颜色: ${tokenColor}`);
  return c;
}

function ratio(fg, bg) {
  return contrast(rgb(fg), rgb(bg));
}

function check(label, fg, bg, min) {
  const value = ratio(fg, bg);
  rows.push({ label, fg, bg, value, min });
  if (value < min) failures.push(`${label}: ${value.toFixed(2)}:1 < ${min}:1`);
}

for (const [name, s] of [['dark', dark], ['light', light]]) {
  // 玻璃按主题自身基底合成（dark 主题下极光基底始终为深色），并核对自动兜底实底
  const toCss = c => `rgba(${c.slice(0, 3).map(Math.round).join(',')},1)`;
  const glass = toCss(composite(rgb(s['--pct-glass-bg']), rgb(s['--pct-bg-base'])));
  const strong = toCss(composite(rgb(s['--pct-glass-bg-strong']), rgb(s['--pct-bg-base'])));
  const solid = s['--pct-glass-solid-fallback'];

  for (const base of ['--pct-bg-base', '--pct-surface', '--pct-bg-elevated']) {
    check(`${name} 正文 ${base}`, s['--pct-text-primary'], s[base], 4.5);
    check(`${name} 次要 ${base}`, s['--pct-text-secondary'], s[base], 4.5);
    check(`${name} 三级 ${base}`, s['--pct-text-tertiary'], s[base], 4.5);
    check(`${name} 控件边界 ${base}`, s['--pct-border-control'], s[base], 3);
  }
  check(`${name} 正文 玻璃`, s['--pct-text-primary'], glass, 4.5);
  check(`${name} 次要 玻璃`, s['--pct-text-secondary'], glass, 4.5);
  check(`${name} 三级 强玻璃`, s['--pct-text-tertiary'], strong, 4.5);
  check(`${name} 正文 兜底实底`, s['--pct-text-primary'], solid, 4.5);
  check(`${name} 次要 兜底实底`, s['--pct-text-secondary'], solid, 4.5);
  check(`${name} 三级 兜底实底`, s['--pct-text-tertiary'], solid, 4.5);
}
for (const [scene, vars] of Object.entries(scenes)) {
  const s = scene.startsWith('light.') ? light : dark;
  check(`场景 ${scene} 强调文字/基底`, vars['--pct-accent-ink'], s['--pct-bg-base'], 4.5);
  check(`场景 ${scene} 强调文字/面板`, vars['--pct-accent-ink'], s['--pct-surface'], 4.5);
  check(`场景 ${scene} 亮文字/强调填充`, vars['--pct-on-accent'], vars['--pct-accent-fill'], 4.5);
}

console.log(`对比度自检：${rows.length} 项，最低 ${Math.min(...rows.map(r => r.value)).toFixed(2)}:1`);
if (failures.length) {
  console.error('失败：');
  for (const f of failures) console.error('  - ' + f);
  process.exit(1);
}
console.log('通过：正文/次要/三级 ≥4.5:1；控件边界 ≥3:1；6 场景 on-accent ≥4.5:1。');
