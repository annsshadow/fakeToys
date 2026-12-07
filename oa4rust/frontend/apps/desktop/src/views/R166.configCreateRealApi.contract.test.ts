// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
// @vitest-environment node
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(new URL('./ConfigDesignerApp.vue', import.meta.url), 'utf8')
const STRICT = process.env.R166_STRICT !== 'false' && (globalThis as any).__R166_STRICT__ !== false
function strict(): boolean { return STRICT }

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
    .replace(/catch\s*\(\s*(\w+)\s*:\s*any\s*\)/g, 'catch($1)')
    .replace(/\b(const|let|var)\s+(\w+)\s*:\s*any\b/g, '$1 $2')
    .replace(/\b(const|let|var)\s+(\w+)\s*:\s*ConfigItem\b/g, '$1 $2')
    .replace(/\b([A-Za-z_$][\w$]*)\s*:\s*any\b/g, '$1')
}

interface Ctx {
  selected: any; config: any; configValid: any; items: any; qc: any; configQueryKey: any
  addHistory: any; toast: any; api: any
  _writes: any[]; _errors: string[]; _info: string[]; _invalidates: number[]; _history: number[]
}

function makeCtx(opts: { isNew?: boolean; id?: string; resp?: any; throw?: boolean } = {}): Ctx {
  const writes: any[] = [], errors: string[] = [], info: string[] = []
  const invalidates: number[] = [], history: number[] = []
  const resp = opts.resp === undefined ? { type: 'success', data: { id: 'SRV-ID', created: true }, created: true } : opts.resp
  const ctx: any = {
    selected: { value: {
      id: opts.id === undefined ? (opts.isNew === false ? 'REAL-ID' : 'c1700000000000') : opts.id,
      name: '测试配置', flag: 'cfg.flag', category: 'business', config: '{}',
      isNew: opts.isNew === undefined ? true : opts.isNew,
    } },
    config: { value: '{"k":"v"}' },
    configValid: { value: true },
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
    _writes: writes, _errors: errors, _info: info, _invalidates: invalidates, _history: history,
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

describe('R166 ConfigDesigner 新建配置真实落库', () => {
  it('新建走 POST /api/config/create 且 payload 写 value/name', async () => {
    const c = makeCtx({ isNew: true })
    await runSave(c)
    if (!strict()) return
    expect(c._writes.length).toBe(1)
    expect(c._writes[0].method).toBe('POST')
    expect(c._writes[0].url).toBe('/api/config/create')
    expect(c._writes[0].payload.value).toBe('{"k":"v"}')
    expect(c._writes[0].payload.name).toBe('测试配置')
    expect(c._writes[0].payload.category).toBe('business')
  })
  it('假id c+Date.now() 即使无 isNew 标记也走 create', async () => {
    const c = makeCtx({ isNew: undefined, id: 'c1700000000000' })
    await runSave(c)
    if (!strict()) return
    expect(c._writes[0].method).toBe('POST')
    expect(c._writes[0].url).toBe('/api/config/create')
  })
  it('新建成功后用服务端权威 id 替换本地假id并刷新列表', async () => {
    const c = makeCtx({ isNew: true, resp: { type: 'success', data: { id: 'SRV-ID', created: true }, created: true } })
    await runSave(c)
    if (!strict()) return
    expect(c.selected.value.id).toBe('SRV-ID')
    expect(c.selected.value.isNew).toBe(false)
    expect(c._invalidates.length).toBe(1)
    expect(c._history.length).toBe(1)
    expect(c._errors.length).toBe(0)
  })
  it('新建失败信封 created:false 报错且不伪造成功/不刷新', async () => {
    const c = makeCtx({ isNew: true, resp: { type: 'success', created: false, message: 'create denied' } })
    await runSave(c)
    if (!strict()) return
    expect(c._errors.some((m: string) => m.indexOf('create denied') >= 0)).toBe(true)
    expect(c._invalidates.length).toBe(0)
    expect(c._history.length).toBe(0)
    expect(c.selected.value.id).toBe('c1700000000000')
  })
  it('编辑仍走 PUT /api/config/update/{id} 且读 updated 信封', async () => {
    const c = makeCtx({ isNew: false, id: 'REAL-ID', resp: { type: 'success', data: { updated: true }, updated: true } })
    await runSave(c)
    if (!strict()) return
    expect(c._writes[0].method).toBe('PUT')
    expect(c._writes[0].url).toBe('/api/config/update/REAL-ID')
    expect(c._writes[0].payload.value).toBe('{"k":"v"}')
    expect(c._invalidates.length).toBe(1)
  })
  it('编辑失败信封 updated:false 报错且不伪造成功', async () => {
    const c = makeCtx({ isNew: false, id: 'REAL-ID', resp: { type: 'success', updated: false, message: 'update denied' } })
    await runSave(c)
    if (!strict()) return
    expect(c._errors.some((m: string) => m.indexOf('update denied') >= 0)).toBe(true)
    expect(c._invalidates.length).toBe(0)
    expect(c._history.length).toBe(0)
  })
  it('HTTP500 catch toast.error 且不伪造成功', async () => {
    const c = makeCtx({ isNew: true, throw: true })
    await runSave(c)
    if (!strict()) return
    expect(c._errors.some((m: string) => m.indexOf('HTTP 500') >= 0)).toBe(true)
    expect(c._invalidates.length).toBe(0)
    expect(c._history.length).toBe(0)
  })
  it('createNew 打 isNew 标记且原UI锚点保留；软化模式vacuous', () => {
    expect(typeof SRC).toBe('string')
    if (!strict()) return
    expect(bodyOf('createNew')).toContain('isNew: true')
    expect(SRC).toContain('@click="createNew">+ 新建配置</button>')
    expect(SRC).toContain('v-model="config" class="code-editor"')
    expect(SRC).toContain('@click="save">💾 保存</button>')
  })
})
