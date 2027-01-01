// SPDX-License-Identifier: AGPL-3.0-or-later
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

export const root = fileURLToPath(new URL('..', import.meta.url));

/** Normalize the harness placeholder in approved preview tokens for comparison. */
export function normalize(text) {
  return String(text).replace(/\{\{SECRET_[a-z0-9]+\}\}/g, '--pct-dur-instant');
}

export function stripComments(text) {
  return text.replace(/\/\*[\s\S]*?\*\//g, '');
}

export function gzipBytes(content) {
  return zlib.gzipSync(Buffer.isBuffer(content) ? content : Buffer.from(content, 'utf8')).length;
}

export function walk(dir, exts) {
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const rel = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walk(rel, exts));
    else if (exts.some(e => entry.name.endsWith(e))) out.push(path.relative(root, rel).replace(/\\/g, '/'));
  }
  return out.sort();
}

/** Parse CSS into blocks with their exact enclosing at-rules (nested @media/@supports/@keyframes). */
export function cssBlocks(css) {
  const clean = stripComments(css);
  const blocks = [];
  let pos = 0;
  function parse(atRules, text) {
    let buf = '';
    for (; pos < text.length; pos++) {
      const ch = text[pos];
      if (ch === '{') {
        const head = buf.trim();
        buf = '';
        const start = ++pos;
        let depth = 1;
        while (pos < text.length && depth > 0) {
          if (text[pos] === '{') depth++;
          else if (text[pos] === '}') depth--;
          if (depth > 0) pos++;
        }
        const body = text.slice(start, pos);
        if (head.startsWith('@')) parse([...atRules, head], body);
        else blocks.push({ selector: head, atRules: [...atRules], body });
      } else if (ch === '}') {
        buf = '';
      } else {
        buf += ch;
      }
    }
  }
  parse([], clean);
  return blocks;
}

export function parseDecls(body) {
  const props = {};
  for (const part of body.split(';')) {
    const line = part.trim();
    if (!line) continue;
    const idx = line.indexOf(':');
    if (idx < 0) continue;
    props[line.slice(0, idx).trim()] = line.slice(idx + 1).trim();
  }
  return props;
}

export function parseColor(input) {
  const s = String(input).trim();
  let m = /^#([0-9a-f]{3,8})$/i.exec(s);
  if (m) {
    let h = m[1];
    if (h.length === 3 || h.length === 4) h = h.split('').map(c => c + c).join('');
    const a = h.length === 8 ? parseInt(h.slice(6, 8), 16) / 255 : 1;
    return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16), a];
  }
  m = /^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/i.exec(s);
  if (m) {
    const a = m[4] === undefined ? 1 : m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4]);
    return [Number(m[1]), Number(m[2]), Number(m[3]), a];
  }
  return null;
}

export function composite(fg, bg) {
  const a = fg[3];
  return [
    fg[0] * a + bg[0] * (1 - a),
    fg[1] * a + bg[1] * (1 - a),
    fg[2] * a + bg[2] * (1 - a),
    1,
  ];
}

export function luminance(rgb) {
  const f = rgb.slice(0, 3).map(v => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * f[0] + 0.7152 * f[1] + 0.0722 * f[2];
}

export function contrast(a, b) {
  const l1 = luminance(a);
  const l2 = luminance(b);
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}
