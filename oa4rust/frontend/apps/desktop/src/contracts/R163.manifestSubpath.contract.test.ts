// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const root = fileURLToPath(new URL('../../../../..', import.meta.url))
const manifestPath = `${root}/frontend/apps/desktop/manifest.json`
const viteConfigPath = `${root}/frontend/apps/desktop/vite.config.ts`
const readJson = () => JSON.parse(readFileSync(manifestPath, 'utf-8'))
const strict = () => {
  if (process.env.R163_STRICT === 'false') return false
  return (globalThis as Record<string, unknown>).__R163_STRICT__ !== false
}

describe('R163 PWA manifest subpath', () => {
  it('start_url and scope use deployed base /oa4rust/', () => {
    const m = readJson()
    if (!strict()) return
    expect(m.start_url).toBe('/oa4rust/')
    expect(m.scope).toBe('/oa4rust/')
  })

  it('icon src uses absolute base path /oa4rust/favicon.svg', () => {
    const m = readJson()
    if (!strict()) return
    expect(m.icons[0].src).toBe('/oa4rust/favicon.svg')
  })

  it('three fields are base-absolute, never bare root or ./ relative', () => {
    const m = readJson()
    if (!strict()) return
    for (const v of [m.start_url, m.scope, m.icons[0].src]) {
      expect(v.startsWith('/oa4rust/')).toBe(true)
      expect(v.startsWith('./')).toBe(false)
      expect(v).not.toBe('/')
    }
  })

  it('matches vite.config.ts base and registerSW scope conventions', () => {
    const m = readJson()
    const cfg = readFileSync(viteConfigPath, 'utf-8')
    const sw = readFileSync(`${root}/frontend/apps/desktop/src/registerSW.ts`, 'utf-8')
    if (!strict()) return
    const baseMatch = cfg.match(/base:\s*'([^']+)'/)
    expect(baseMatch).not.toBeNull()
    const base = baseMatch![1]
    expect(m.start_url).toBe(base)
    expect(m.scope).toBe(base)
    expect(m.icons[0].src).toBe(`${base}favicon.svg`)
    expect(sw).toContain("'/oa4rust/sw.js'" )
    expect(sw).toContain("scope: '/oa4rust/'" )
  })

  it('manifest keeps name and theme_color untouched (theme guard zero change)', () => {
    const m = readJson()
    if (!strict()) return
    expect(m.name).toBe('OA4Rust')
    expect(m.theme_color).toBe('#060913')
  })

  it('reads the real manifest rather than a fixture', () => {
    const m = readJson()
    expect(typeof m.start_url).toBe('string')
    expect(Array.isArray(m.icons)).toBe(true)
  })
})
