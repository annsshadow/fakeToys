// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
// @vitest-environment node
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(new URL('./FormDesigner.vue', import.meta.url), 'utf8')
const STRICT = process.env.R165_STRICT !== 'false' && (globalThis as any).__R165_STRICT__ !== false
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
    .replace(/\b([A-Za-z_$][\w$]*)\s*:\s*any\b/g, '$1')
}

function makeHelper(): (r: any) => boolean {
  const body = stripTs(bodyOf('formDesignerWriteSucceeded'))
  if (!body) return () => false
  return (r: any) => !!new Function('resp', '"use strict"; ' + body)(r)
}

interface Ctx {
  currentForm: any; routeAppId: any; layoutConfig: any; mobileLayout: any
  validationRules: any; validationGroups: any
  serializeFormDefinition: any; formSavePayload: any
  api: any; loadForms: any; loadForm: any; toast: any; showToast: any
  publishVersions: any; formDesignerWriteSucceeded: any
  _writes: any[]; _info: string[]; _errors: string[]
}

function makeCtx(resp: any, opts: { id?: string; postId?: string; putThrow?: boolean } = {}): Ctx {
  const writes: any[] = [], info: string[] = [], errors: string[] = []
  const ctx: any = {
    currentForm: { value: {
      id: opts.id === undefined ? 'R165-FORM' : opts.id,
      name: '测试表单', flag: '', appId: 'default', status: 'draft',
      fields: [], definition: {},
    } },
    routeAppId: { value: 'default' },
    layoutConfig: { value: { columns: 1, gutter: 16 } },
    mobileLayout: { value: { root: [], columns: 1, gutter: 16 } },
    validationRules: { value: {} }, validationGroups: { value: {} },
    serializeFormDefinition: (def: any) => def,
    formSavePayload: (def: any, meta: any) => Object.assign({ definition: def }, meta),
    api: {
      put: async (url: string, payload: any) => {
        writes.push({ method: 'PUT', url, payload })
        if (opts.putThrow) throw new Error('HTTP 500')
        return resp
      },
      post: async (url: string, payload: any) => {
        writes.push({ method: 'POST', url, payload })
        return { data: { id: opts.postId || 'NEWID' } }
      },
    },
    loadForms: async () => {},
    loadForm: async () => {},
    toast: { info: (m: string) => info.push(m), error: (m: string) => errors.push(m) },
    showToast: (m: string, kind: string) => kind === 'error' ? errors.push(m) : info.push(m),
    publishVersions: { value: [] },
    _writes: writes, _info: info, _errors: errors,
  }
  return ctx as Ctx
}

async function runPublish(ctx: Ctx, helper: (r: any) => boolean) {
  const body = stripTs(bodyOf('publishForm'))
  const pre = [
    '"use strict";',
    'var currentForm = ctx.currentForm;',
    'var routeAppId = ctx.routeAppId;',
    'var layoutConfig = ctx.layoutConfig;',
    'var mobileLayout = ctx.mobileLayout;',
    'var validationRules = ctx.validationRules;',
    'var validationGroups = ctx.validationGroups;',
    'var serializeFormDefinition = ctx.serializeFormDefinition;',
    'var formSavePayload = ctx.formSavePayload;',
    'var api = ctx.api;',
    'var loadForms = ctx.loadForms;',
    'var loadForm = ctx.loadForm;',
    'var toast = ctx.toast;',
    'var showToast = ctx.showToast;',
    'var publishVersions = ctx.publishVersions;',
    'var formDesignerWriteSucceeded = helper;',
    'return (async function () {' + body + '})();',
  ].join(' ')
  await new Function('ctx', 'helper', pre)(ctx, helper)
}

describe('R165 publishForm 真实API持久化', () => {
  it('成功后 PUT /api/form/{id} 且 payload.status=published', async () => {
    const c = makeCtx({ type: 'success', data: { id: 'R165-FORM', saved: true, status: 'published' } })
    await runPublish(c, makeHelper())
    if (!strict()) return
    const put = c._writes.filter((w: any) => w.method === 'PUT')
    expect(put.length).toBe(1)
    expect(put[0].url).toBe('/api/form/R165-FORM')
    expect(put[0].payload.status).toBe('published')
  })
  it('成功信封核验后 unshift 服务端权威值，不再 Date.now 假 id', async () => {
    const c = makeCtx({ type: 'success', data: { id: 'R165-FORM', saved: true, status: 'published', version: 'v-SERVER', publishedAt: 1700000000000, publishedBy: '服务端用户' } })
    await runPublish(c, makeHelper())
    if (!strict()) return
    expect(c.publishVersions.value.length).toBe(1)
    const p = c.publishVersions.value[0]
    expect(p.id).toBe('R165-FORM')
    expect(p.version).toBe('v-SERVER')
    expect(p.publishedBy).toBe('服务端用户')
    expect(p.publishedAt).toBe(1700000000000)
    expect(p.status).toBe('published')
  })
  it('失败信封 toast.error 且不 unshift 假成功记录', async () => {
    const c = makeCtx({ type: 'error', message: 'publish denied' })
    await runPublish(c, makeHelper())
    if (!strict()) return
    expect(c.publishVersions.value.length).toBe(0)
    expect(c._errors.some((m: string) => m.indexOf('publish denied') >= 0)).toBe(true)
    expect(c._info.length).toBe(0)
  })
  it('HTTP500 catch toast.error 且不 unshift', async () => {
    const c = makeCtx(null, { putThrow: true })
    await runPublish(c, makeHelper())
    if (!strict()) return
    expect(c.publishVersions.value.length).toBe(0)
    expect(c._errors.some((m: string) => m.indexOf('HTTP 500') >= 0)).toBe(true)
  })
  it('无 id 先 POST /api/form 再 PUT published', async () => {
    const c = makeCtx({ type: 'success', data: { saved: true } }, { id: '', postId: 'NEW-FORM' })
    await runPublish(c, makeHelper())
    if (!strict()) return
    expect(c._writes[0].method).toBe('POST')
    expect(c._writes[0].url).toBe('/api/form')
    expect(c._writes[1].method).toBe('PUT')
    expect(c._writes[1].url).toBe('/api/form/NEW-FORM')
    expect(c._writes[1].payload.status).toBe('published')
  })
  it('publishForm 为 async 且成功路径读回权威状态', async () => {
    if (!strict()) return
    expect(SRC).toMatch(/async function publishForm\(/)
    expect(bodyOf('publishForm')).toMatch(/loadForm|loadForms/)
    expect(SRC).toMatch(/status === 'published'|status: 'published'/)
  })
  it('保留原UI：面板/按钮/ref/打开函数结构不删不改名', () => {
    if (!strict()) return
    expect(SRC).toContain('v-if="showPublishPanel"')
    expect(SRC).toContain('@click="publishForm()"')
    expect(SRC).toContain('发布当前版本')
    expect(SRC).toContain('function openPublishPanel()')
    expect(SRC).toContain('const publishVersions = ref<')
    expect(SRC).toContain('p.version')
  })
})
