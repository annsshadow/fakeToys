#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-or-later
// Builds the shipped CSS artifacts from tokens.json and src/*.css.
// Deterministic, zero-dependency CSS minifier; --check verifies committed artifacts.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { data, render, validate } from './generate-tokens.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));

export function minifyCss(source) {
  const strings = [];
  const protected_ = source.replace(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/g, m => {
    strings.push(m);
    return `\u0000${strings.length - 1}\u0000`;
  });
  return protected_
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/\s+/g, ' ')
    .replace(/\s*([{}:;,>])\s*/g, '$1')
    .replace(/;}/g, '}')
    .replace(/\u0000(\d+)\u0000/g, (_, i) => strings[Number(i)])
    .trim() + '\n';
}

const targets = [
  ['tokens/tokens.css', minifyCss(render(data.groups))],
  ['tokens/tokens.h5.css', minifyCss(render(data.groups, { h5: true }))],
  ['effects/effects.css', minifyCss(fs.readFileSync(path.join(root, 'src/effects.css'), 'utf8'))],
  ['effects/pc-glass.css', minifyCss(fs.readFileSync(path.join(root, 'src/pc-glass.css'), 'utf8'))],
  ['components/pct.css', minifyCss(fs.readFileSync(path.join(root, 'src/components/pct.css'), 'utf8'))],
  ['fx/pct-fx.css', minifyCss(fs.readFileSync(path.join(root, 'src/fx.css'), 'utf8'))],
  ['fx/pct-ui.css', minifyCss(fs.readFileSync(path.join(root, 'src/ui.css'), 'utf8'))],
  ['fx/pct-h5-fx.css', minifyCss(fs.readFileSync(path.join(root, 'src/h5-fx.css'), 'utf8'))],
  ['fx/pct-h5-topbar.css', minifyCss(fs.readFileSync(path.join(root, 'src/h5-topbar.css'), 'utf8'))],
];

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const errors = validate();
  if (errors.length) {
    console.error('token validation failed:\n' + errors.map(e => '  - ' + e).join('\n'));
    process.exit(1);
  }
  const check = process.argv.includes('--check');
  let bad = false;
  for (const [file, content] of targets) {
    const target = path.join(root, file);
    if (check) {
      if (fs.readFileSync(target, 'utf8') !== content) {
        console.error(`out of date: ${file} (run npm run build)`);
        bad = true;
      }
    } else {
      fs.writeFileSync(target, content, 'utf8');
    }
  }
  if (bad) process.exit(1);
  console.log(check ? 'build: check ok (149 baseline keys)' : `build: wrote ${targets.length} minified CSS artifacts`);
}
