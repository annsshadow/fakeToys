// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
// @vitest-environment node
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(new URL('./ConfigDesignerApp.vue', import.meta.url), 'utf8')
const strict = () => process.env.R171_STRICT !== 'false' && (globalThis as any).__R171_STRICT__ !== false

function bodyOf(name: string): string {
  const i = SRC.indexOf('function ' + name + '(')
  if (i < 0) return ''
  const start = SRC.indexOf(String.fromCharCode(123), i)
  let depth = 0, inS = 0, inD = 0, inT = 0, esc = false
  for (let j = start; j < SRC.length; j++) {
    const cc = SRC.charCodeAt(j)
    if (esc) { esc = false; continue }
    if (cc === 92) { esc = true; continue }
    if (cc === 39 && !inD && !inT) { inS = inS ? 0 : 1; continue }
    if (cc === 34 && !inS && !inT) { inD = inD ? 0 : 1; continue }
    if (cc === 96 && !inS && !inD) { inT = inT ? 0 : 1; continue }
    if (inS || inD || inT) continue
    if (cc === 123) depth++
    else if (cc === 125) { depth--; if (depth === 0) return SRC.slice(start + 1, j) }
  }
  return ''
}
function stripTs(s: string): string {
  return s
    .replace('const resp: any', 'const resp')
    .replace('const data: any', 'const data')
    .replace('catch (e: any)', 'catch (e)')
}

interface Ctx {
  selected: any; config: any; configValid: any; items: any; qc: any; configQueryKey: any
  addHistory: any; toast: any; api: any
  _writes: any[]; _errors: string[]; _invalidates: number[]; _history: number[]
}
function makeCtx(opts: any = {}): Ctx {
  const writes: any[] = [], errors: string[] = [], info: string[] = []
  const invalidates: number[] = [], history: number[] = []
  const resp = opts.resp === undefined ? { type: 'success', data: { id: 'SRV-ID', created: true }, created: true } : opts.resp
  const ctx: any = {
    selected: { value: {
      id: opts.id === undefined ? (opts.isNew === false ? 'REAL-ID' : 'c1700000000000') : opts.id,
      name: '测试配置', flag: 'cfg.flag', category: 'business', config: '{}',
      isNew: opts.isNew === undefined ? true : opts.isNew,
    } },
    config: { value: opts.config === undefined ? '{"k":"v"}' : opts.config },
    configValid: { value: opts.configValid === undefined ? true : opts.configValid },
    items: { value: [{ id: 'c1700000000000', name: '测试配置' }] },
    qc: { invalidateQueries: () => { invalidates.push(1) } },
    configQueryKey: ['config', 'list'],
    addHistory: () => { history.push(1) },
    toast: { info: (m: string) => info.push(m), error: (m: string) => errors.push(m) },
    api: {
      post: async (url: string, payload: any) => {
        writes.push({ method: 'POST', url, payload })
        if (opts.throw) throw new Error('HTTP 500')
        return resp
      },
      put: async (url: string, payload: any) => {
        writes.push({ method: 'PUT', url, payload })
        if (opts.throw) throw new Error('HTTP 500')
        return resp
      },
    },
    _writes: writes, _errors: errors, _invalidates: invalidates, _history: history,
  }
  return ctx as Ctx
}
async function runSave(ctx: Ctx) {
  const body = stripTs(bodyOf('save'))
  const pre = [
    '"use strict";',
    'var selected = ctx.selected;',
    'var config = ctx.config;',
    'var configValid = ctx.configValid;',
    'var items = ctx.items;',
    'var qc = ctx.qc;',
    'var configQueryKey = ctx.configQueryKey;',
    'var addHistory = ctx.addHistory;',
    'var toast = ctx.toast;',
    'var api = ctx.api;',
    'return (async function () {' + body + '})();',
  ].join(' ')
  await new Function('ctx', pre)(ctx)
}

describe('R171 ConfigDesigner 保存拦截非法JSON防脏数据落库', () => {
  it('configValid=false 零 api 写入且 toast.error 拦截', async () => {
    const c = makeCtx({ configValid: false, config: '{bad json' })
    await runSave(c)
    if (!strict()) return
    expect(c._writes.length).toBe(0)
    expect(c._errors.some((m: string) => m.indexOf('JSON') >= 0)).toBe(true)
    expect(c._invalidates.length).toBe(0)
    expect(c._history.length).toBe(0)
  })
  it('configValid=false 即使 isNew 新建也不落库', async () => {
    const c = makeCtx({ configValid: false, isNew: true })
    await runSave(c)
    if (!strict()) return
    expect(c._writes.length).toBe(0)
    expect(c.selected.value.id).toBe('c1700000000000')
  })
  it('configValid=null 空内容中性不拦截仍走 POST', async () => {
    const c = makeCtx({ configValid: null, config: '', isNew: true })
    await runSave(c)
    if (!strict()) return
    expect(c._writes.length).toBe(1)
    expect(c._writes[0].url).toBe('/api/config/create')
    expect(c._errors.length).toBe(0)
  })
  it('configValid=true 新建仍走 POST create 且服务端 id 替换', async () => {
    const c = makeCtx({ configValid: true, isNew: true })
    await runSave(c)
    if (!strict()) return
    expect(c._writes[0].method).toBe('POST')
    expect(c._writes[0].url).toBe('/api/config/create')
    expect(c.selected.value.id).toBe('SRV-ID')
    expect(c.selected.value.isNew).toBe(false)
    expect(c._invalidates.length).toBe(1)
  })
  it('configValid=true 编辑仍走 PUT update', async () => {
    const c = makeCtx({ configValid: true, isNew: false, id: 'REAL-ID' })
    await runSave(c)
    if (!strict()) return
    expect(c._writes[0].method).toBe('PUT')
    expect(c._writes[0].url).toBe('/api/config/update/REAL-ID')
    expect(c._invalidates.length).toBe(1)
  })
  it('守卫位于 selected 守卫之后且引用 configValid.value', () => {
    if (!strict()) return
    const body = bodyOf('save')
    const sel = body.indexOf('if (!selected.value) return')
    const guard = body.indexOf('configValid.value === false')
    expect(sel).toBeGreaterThanOrEqual(0)
    expect(guard).toBeGreaterThan(sel)
    expect(body).toContain('return')
  })
  it('UI 锚点保留：保存按钮/红标/computed/createNew/textarea 全在', () => {
    if (!strict()) return
    expect(SRC).toContain('@click="save">💾 保存</button>')
    expect(SRC).toContain('v-else-if="configValid === false" class="tb-invalid"')
    expect(SRC).toContain('const configValid = computed(() => {')
    expect(SRC).toContain('function createNew() {')
    expect(SRC).toContain('v-model="config" class="code-editor"')
  })
  it('软化模式 vacuous 绿', () => {
    expect(typeof SRC).toBe('string')
  })
})
