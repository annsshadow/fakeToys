// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/** #677/#678/#681/#682/#683/#685 移动发起流程真函数体回归。 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'start.vue'), 'utf8')
const setup = src.slice(src.indexOf('<script setup lang="ts">'), src.indexOf('</script>'))
const tailScript = src.slice(src.indexOf('<script lang="ts">'), src.indexOf('</style>'))

function slice(source: string, startMarker: string, endMarker: string): string {
  const a = source.indexOf(startMarker)
  const b = source.indexOf(endMarker, a + startMarker.length)
  expect(a, '缺少 ' + startMarker).toBeGreaterThan(-1)
  expect(b, '缺少 ' + endMarker).toBeGreaterThan(a)
  return source.slice(a, b)
}

let compiled = ''
let draftCompiled = ''
beforeEach(async () => {
  const code = [
    slice(setup, 'function pickProcess(', '/** 把续作记录里的表单值'),
    slice(setup, 'async function loadApprovers', 'async function loadBoundForm'),
    slice(setup, 'async function submit()', '/** 只清自己的续作槽'),
    slice(setup, 'async function uploadAttachment(', 'function removeAttachment('),
  ].join('\n')
  const js = (await transformWithEsbuild(code, 'mobile-start.ts', { loader: 'ts', format: 'cjs', target: 'es2022' })).code
  compiled = js + '\nmodule.exports = { pickProcess, loadApprovers, onApproverChange, submit, uploadAttachment }'
  const draftCode = slice(tailScript, 'async function loadDraft(', '</script>')
  const djs = (await transformWithEsbuild(draftCode, 'mobile-draft.ts', { loader: 'ts', format: 'cjs', target: 'es2022' })).code
  draftCompiled = djs + '\nmodule.exports = { loadDraft, applyDraft }'
})
afterEach(() => vi.unstubAllGlobals())

function run(opts: Record<string, any> = {}) {
  const calls = { startWork: [] as any[], uploads: 0, boundForms: [] as string[] }
  const toasts: string[] = []
  const h = {
    processes: { value: [{ id: 'p-1', name: '普通流程', createTime: '' }] },
    selectedProcessId: { value: 'p-1' },
    selectedProcessName: { value: '普通流程' },
    title: { value: '标题' },
    fields: { value: [] as any[] },
    groups: { value: [] },
    values: { value: {} as Record<string, string> },
    errors: { value: {} as Record<string, string> },
    attachments: { value: {} as Record<string, Array<{ id: string; name: string }>> },
    submitting: { value: false },
    createdWorkId: { value: '' },
    submitTip: { value: '' },
    formResolved: { value: true },
    formLoading: { value: false },
    formError: { value: '' },
    showForm: { value: false },
    uploadingKey: { value: '' },
    approvers: { value: [] as Array<{ id: string; name: string }> },
    approverId: { value: '' },
    isGeneralApproval: { value: false },
    formGate: { begin: () => 1, isLatest: () => true },
    attachmentGate: (() => { let n = 0; return { begin: () => ++n, isLatest: (t: number) => t === n } })(),
    calls, toasts,
  }
  // 把用例覆写的状态同步回 h，保证断言读取的 ref 与脚本执行的 ref 是同一个对象。
  Object.assign(h, opts)
  const sandbox: Record<string, any> = {
    exports: {}, module: { exports: {} }, Error, Promise, String, Number, Array, Object,
    ...h,
    loadBoundForm: (id: string) => { calls.boundForms.push(id) },
    computed: (fn: () => any) => ({ get value() { return fn() } }),
    onceAction: () => true,
    validateSimpleForm: () => ({}),
    initialValues: () => ({}),
    parseMobileForm: () => ({ fields: [], groups: [] }),
    describeLoadError: (prefix: string, e: any) => prefix + ':' + String(e?.message ?? e),
    readPendingWork: () => null,
    writePendingWork: () => {},
    feedback: { success: (m: string) => toasts.push(m), error: (m: string) => toasts.push(m) },
    uni: {
      showToast: (o: any) => toasts.push(String(o.title ?? '')),
      setStorageSync: () => {},
      switchTab: () => {},
    },
    savePendingWork: () => {},
    clearPendingWork: () => {},
    dropPendingWork: () => {},
    dropPendingWorkIfOwned: () => {},
    clearStartIdempotencyKey: () => {},
    getOrCreateStartIdempotencyKey: () => 'idem-1',
    isWorkGone: () => false,
    myFolder: () => 'u1',
    processApi: {
      approvers: async () => ({ data: [{ id: 'u-9', name: '张审批' }] }),
      getProcess: async () => ({ data: { begin: { form: 'F1' } } }),
      getForm: async () => ({ data: {} }),
      startWork: async (...args: any[]) => { calls.startWork.push(args); return { data: { id: 'work-1' } } },
      saveWorkData: async () => ({}),
    },
    fileApi: { upload: async () => { calls.uploads += 1; return opts.uploadResult ?? { data: { id: 'att-A', name: 'a.png' } } } },
  }
  vm.createContext(sandbox)
  new vm.Script(compiled).runInContext(sandbox)
  return { ...h, ...sandbox.module.exports, sandbox }
}

function runDraft(ctxOverrides: Record<string, any>) {
  const sandbox: Record<string, any> = { exports: {}, module: { exports: {} }, Error, Promise, String, Number, Array, Object,
    describeLoadError: (p: string) => p,
    ...ctxOverrides,
  }
  vm.createContext(sandbox)
  new vm.Script(draftCompiled).runInContext(sandbox)
  return sandbox.module.exports
}

describe('移动端发起流程 #677/#678/#681/#682/#683/#685', () => {
  it('#677 通用申请未选审批人不建单，选中后随 startWork 传入 approver', async () => {
    const h = run({ isGeneralApproval: { value: true }, approverId: { value: '' } })
    await h.submit()
    expect(h.calls.startWork.length).toBe(0)
    expect(h.submitTip.value).toContain('请选择审批人')
    h.approverId.value = 'u-9'
    await h.submit()
    expect(h.calls.startWork.length).toBe(1)
    expect(h.calls.startWork[0][3]).toEqual({ approver: 'u-9' })
    // loadApprovers 拉取真实可选人员。
    await h.loadApprovers()
    expect(h.approvers.value).toEqual([{ id: 'u-9', name: '张审批' }])
  })

  it('#678 startableProcesses 命中发起专用全量端点', async () => {
    const urls: string[] = []
    vi.stubGlobal('uni', { request: (o: any) => { urls.push(o.url); o.success({ statusCode: 200, data: { data: [] } }) } })
    const { processApi } = await import('../../services/index')
    await processApi.startableProcesses()
    expect(urls).toEqual(['/processplatform/service/processing/startable'])
  })

  it('#681 草稿附件还原为附件列表，必填校验与提交共用最终附件集合', async () => {
    const h = run()
    const ctx = {
      processes: { value: [{ id: 'p-1', name: '普通流程' }] },
      title: { value: '' },
      values: { value: {} },
      fields: { value: [{ key: 'proof', type: 'attachment' }] },
      attachments: { value: {} },
      selectedProcessId: { value: '' },
      selectedProcessName: { value: '' },
      draftNotice: { value: '' },
      draftError: { value: '' },
      loadBoundForm: async () => {},
      draftApi: { get: async () => ({ data: { title: '草稿', process: 'p-1', data: { proof: 'f1,f2', note: 'x' } } }) },
    }
    const { applyDraft } = runDraft(ctx)
    await applyDraft('p-1', { proof: 'f1,f2', note: 'x' }, ctx)
    expect((ctx.attachments.value as Record<string, unknown>).proof).toEqual([{ id: 'f1', name: 'f1' }, { id: 'f2', name: 'f2' }])
    expect((ctx.values.value as Record<string, unknown>).proof).toBe('f1,f2')
    h.selectedProcessId.value = 'p-1'
    h.fields.value = [{ key: 'proof', type: 'attachment', label: '附件', required: true }]
    h.values.value = { ...ctx.values.value }
    h.attachments.value = { ...ctx.attachments.value }
    await h.submit()
    expect(h.calls.startWork.length).toBe(1)
  })

  it('#682 表单加载中或加载失败时禁止建单', async () => {
    const h = run({ formResolved: { value: false }, formLoading: { value: true } })
    await h.submit()
    expect(h.calls.startWork.length).toBe(0)
    expect(h.submitTip.value).toContain('表单尚未加载完成')
    h.formLoading.value = false
    h.formResolved.value = false
    h.formError.value = '表单加载失败'
    await h.submit()
    expect(h.calls.startWork.length).toBe(0)
    expect(h.submitTip.value).toContain('表单加载失败')
  })

  it('#683 附件上传未完成时禁止发起', async () => {
    const h = run({ uploadingKey: { value: 'proof' } })
    await h.submit()
    expect(h.calls.startWork.length).toBe(0)
    expect(h.submitTip.value).toContain('附件上传完成')
  })

  it('#685 上传 A 期间切到 B，A 的成功不污染 B 的附件', async () => {
    let release!: (v: unknown) => void
    const gate = new Promise((r) => { release = r })
    const h = run({
      processes: { value: [{ id: 'A', name: '流程 A' }, { id: 'B', name: '流程 B' }] },
      selectedProcessId: { value: 'A' },
      fileApi: { upload: async () => { await gate; return { data: { id: 'att-A', name: 'a.png' } } } },
    })
    const pending = h.uploadAttachment({ key: 'proof', type: 'attachment' }, '/tmp/a.png', 'a.png')
    h.pickProcess({ id: 'B', name: '流程 B' })
    release({ data: { id: 'att-A', name: 'a.png' } })
    await pending
    expect(h.attachments.value).toEqual({})
    expect(h.uploadingKey.value).toBe('')
  })
})
