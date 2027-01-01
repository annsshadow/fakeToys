#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-or-later
// Zero-dependency token validation and CSS rendering.
// Single source of truth: tokens/tokens.json.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const root = fileURLToPath(new URL('..', import.meta.url));
export const data = JSON.parse(fs.readFileSync(path.join(root, 'tokens/tokens.json'), 'utf8'));

export const SCENE_SLOTS = [
  '--pct-accent-fill',
  '--pct-accent-hover',
  '--pct-on-accent',
  '--pct-accent-ink',
  '--pct-accent-soft',
  '--pct-accent-glow',
  '--pct-accent-2',
  '--pct-accent-2-ink',
  '--pct-aurora-opacity',
  '--pct-glow-strength',
];

const H5_EXCLUDED_KEY = /^--pct-(glass-|gradient-|aurora-blobs|glow-accent)/;

export function validate() {
  const errors = [];
  const groups = data.groups;
  const allKeys = new Set(groups.flatMap(g => Object.keys(g.props)));
  const pctKeys = [...allKeys].filter(k => k.startsWith('--pct-'));

  if (pctKeys.length !== 149) errors.push(`expected 149 baseline --pct-* keys, got ${pctKeys.length}`);
  const dark = groups.find(g => g.id === 'semantic.dark');
  const light = groups.find(g => g.id === 'semantic.light');
  if (!dark || !light) errors.push('missing semantic.dark / semantic.light');
  else {
    const dk = Object.keys(dark.props).filter(k => k.startsWith('--pct-')).sort();
    const lk = Object.keys(light.props).filter(k => k.startsWith('--pct-')).sort();
    if (dk.join(' ') !== lk.join(' ')) errors.push('dark/light semantic --pct-* keys differ');
    if (dark.props['color-scheme'] !== 'dark' || light.props['color-scheme'] !== 'light') {
      errors.push('color-scheme must be dark/light');
    }
  }

  for (const g of groups.filter(g => g.role === 'scene')) {
    const keys = Object.keys(g.props).sort();
    if (keys.join(' ') !== [...SCENE_SLOTS].sort().join(' ')) {
      errors.push(`${g.id}: scene slots must equal the 10-key whitelist`);
    }
  }
  if (groups.filter(g => g.role === 'scene').length !== 6) errors.push('expected 6 scene groups');

  for (const g of groups) {
    for (const [k, v] of Object.entries(g.props)) {
      if (!/^(--[a-z0-9-]+|color-scheme)$/.test(k)) errors.push(`${g.id}: invalid property name ${k}`);
      if (/[{}]/.test(v)) errors.push(`${g.id}: invalid value for ${k}`);
      for (const ref of v.matchAll(/var\((--[a-z0-9-]+)/g)) {
        if (!allKeys.has(ref[1])) errors.push(`${g.id}: ${k} references undeclared ${ref[1]}`);
      }
    }
  }

  const preview = fileURLToPath(new URL('../../../docs/design/preview/tokens.css', import.meta.url));
  if (fs.existsSync(preview)) {
    const css = fs.readFileSync(preview, 'utf8');
    const baselineKeys = new Set([...css.matchAll(/(--pct-[a-z0-9-]+)\s*:/g)].map(m => m[1]));
    for (const k of baselineKeys) if (!allKeys.has(k)) errors.push(`missing approved baseline key ${k}`);
    for (const k of data.baseline.normalizedKeys) if (!allKeys.has(k)) errors.push(`missing normalized key ${k}`);
  }
  return errors;
}

export function render(groups, { h5 = false } = {}) {
  const out = [];
  for (const g of groups) {
    if (h5 && !g.scope.includes('h5')) continue;
    const props = h5
      ? Object.entries(g.props).filter(([k]) => !H5_EXCLUDED_KEY.test(k))
      : Object.entries(g.props);
    if (!props.length) continue;
    out.push(`${g.selector}{${props.map(([k, v]) => `${k}:${v}`).join(';')}}`);
  }
  return out.join('\n') + '\n';
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const errors = validate();
  if (errors.length) {
    console.error('token validation failed:\n' + errors.map(e => '  - ' + e).join('\n'));
    process.exit(1);
  }
  console.log('tokens: validation ok (149 baseline keys)');
}
