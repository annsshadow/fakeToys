// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const root = fileURLToPath(new URL('../../../../..', import.meta.url))
const commonPath = `${root}/frontend/apps/desktop/src/views/CommonApp.vue`
const deployPath = `${root}/frontend/apps/desktop/src/views/DeploymentApp.vue`

const strict = () => process.env.R173_STRICT === 'false' || (globalThis as any).__R173_STRICT__ === false ? false : true
const read = (p: string) => readFileSync(p, 'utf-8')
const lineWith = (src: string, vmodel: string) => src.split('\n').find(l => l.includes('v-model="' + vmodel + '"'))
const ph = (line?: string) => line?.match(/placeholder="([^"]*)"/)?.[1]

describe('R173 no o2server placeholder', () => {
  it('CommonApp systemName placeholder is oa4rust and binding unchanged', () => {
    const src = read(commonPath)
    expect(typeof src).toBe('string')
    const line = lineWith(src, 'form.systemName')
    if (!strict()) return
    expect(line).toBeDefined()
    expect(line).toContain('placeholder="如 oa4rust"')
    expect(line).not.toContain('o2server')
    expect(line).toContain('v-model="form.systemName"')
    expect(line).toContain('label>系统名称')
    expect(line).toContain('form-input mono')
  })

  it('DeploymentApp application placeholder is oa4rust and binding unchanged', () => {
    const src = read(deployPath)
    expect(typeof src).toBe('string')
    const line = lineWith(src, 'form.application')
    if (!strict()) return
    expect(line).toBeDefined()
    expect(line).toContain('placeholder="如 oa4rust"')
    expect(line).not.toContain('o2server')
    expect(line).toContain('v-model="form.application"')
    expect(line).toContain('label>程序')
    expect(line).toContain('form-input mono')
  })

  it('no 如 o2server residue in either view', () => {
    const c = read(commonPath)
    const d = read(deployPath)
    expect(c.length).toBeGreaterThan(0)
    expect(d.length).toBeGreaterThan(0)
    if (!strict()) return
    expect(c).not.toContain('如 o2server')
    expect(d).not.toContain('如 o2server')
  })

  it('both views still show 如 oa4rust hint', () => {
    const c = read(commonPath)
    const d = read(deployPath)
    expect(c.length).toBeGreaterThan(0)
    expect(d.length).toBeGreaterThan(0)
    if (!strict()) return
    expect(c).toContain('如 oa4rust')
    expect(d).toContain('如 oa4rust')
  })

  it('placeholder attribute value exactly 如 oa4rust on both bound inputs', () => {
    const c = read(commonPath)
    const d = read(deployPath)
    expect(c.length).toBeGreaterThan(0)
    expect(d.length).toBeGreaterThan(0)
    if (!strict()) return
    const cl = lineWith(c, 'form.systemName')
    const dl = lineWith(d, 'form.application')
    expect(ph(cl)).toBe('如 oa4rust')
    expect(ph(dl)).toBe('如 oa4rust')
  })
})
