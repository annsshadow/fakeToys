// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 体积实测记录：按端统计 gzip 增量（公共层 + 适配器 + 主题同步逻辑）。
 * 用户决策（m00833）：取消体积预算，只看运行流畅；本脚本只记录实测，永不以体积判失败。
 * 运行流畅（INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms、canvas ≤1、DPR ≤2、离屏即停、
 * 0 webfont / 0 外链）由白名单、对比度与 pc-shell 静态/运行时守卫负责。
 */
import fs from 'node:fs';
import path from 'node:path';
import { root, gzipBytes } from './lib.mjs';

const files = {
  'tokens.css': 'tokens/tokens.css',
  'tokens.h5.css': 'tokens/tokens.h5.css',
  'pc-glass.css': 'effects/pc-glass.css',
  'effects.css': 'effects/effects.css',
  'components/pct.css': 'components/pct.css',
  'theme-init.js': 'theme-init.js',
  'fx/pct-fx.css (按需)': 'fx/pct-fx.css',
  'fx/pct-ui.css (按需)': 'fx/pct-ui.css',
  'fx/loader.js (按需)': 'fx/loader.js',
  'adapter/oa4rust': 'adapters/oa4rust/theme.css',
  'adapter/laiyipao': 'adapters/laiyipao/theme.css',
  'adapter/augmentor': 'adapters/augmentor/theme.ts',
  'adapter/h5': 'adapters/h5/theme.css',
};
const size = {};
for (const [key, rel] of Object.entries(files)) {
  size[key] = gzipBytes(fs.readFileSync(path.join(root, rel)));
}

const pcCore = size['tokens.css'] + size['pc-glass.css'] + size['effects.css'] + size['components/pct.css'] + size['theme-init.js'];
const h5Core = size['tokens.h5.css'] + size['theme-init.js'];
const ends = {
  oa4rust: pcCore + size['adapter/oa4rust'],
  laiyipao: pcCore + size['adapter/laiyipao'],
  augmentor: pcCore + size['adapter/augmentor'],
  h5: h5Core + size['adapter/h5'],
};

console.log('gzip 体积明细（字节；fx/* 为按需异步 chunk，不计入按端首屏增量）:');
for (const [k, v] of Object.entries(size)) console.log(`  ${k.padEnd(20)} ${v}`);
console.log(`  PC 公共核心         ${pcCore}`);
console.log(`  H5 公共核心         ${h5Core}`);
console.log('按端增量实测（gzip 字节，仅记录、无预算上限）:');
for (const [k, v] of Object.entries(ends)) {
  console.log(`  ${k.padEnd(20)} ${v} B`);
}
console.log('通过：体积仅记录实测值，不设上限；运行流畅守卫独立生效。');
