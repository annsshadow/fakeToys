// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t27/t34 · 跨页面回归：离开 start 页再回来，已创建的实例必须被复用。
 *
 * createdWorkId 只活在页面内存里，t14 的续作提示只覆盖「不离开页面」。这里断言
 * restorePendingWork() 从 storage 恢复最近一条，pickProcess() 切换流程时恢复该流程
 * 自己的那一条（多槽，t34），互不覆盖；过期记录不恢复。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'
import {
  PENDING_WORK_KEY,
  PENDING_WORK_TTL_MS,
  clearPendingWork,
  readPendingWork as realReadPendingWork,
  readPendingWorks as realReadPendingWorks,
  savePendingWork,
  type SyncStorage,
} from './pendingWork'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'start.vue'), 'utf8')

let restoreCode = ''
let pickCode = ''
let applyCode = ''
let reconcileCode = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = open >= 0 && close > open ? source.slice(open + 1, close) : ''

  const start = body.indexOf('function restorePendingWork')
  expect(start, 'start.vue 必须有 restorePendingWork').toBeGreaterThan(-1)
  const end = body.indexOf('onLoad(async', start)
  expect(end, 'restorePendingWork 之后必须有 onLoad 边界').toBeGreaterThan(start)
  const restoreJs = (
    await transformWithEsbuild(body.slice(start, end), 't34-start-restore.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  restoreCode = `${restoreJs}\nmodule.exports = { restorePendingWork, dropPendingWork }`

  const pickStart = body.indexOf('function pickProcess')
  expect(pickStart, 'start.vue 必须有 pickProcess').toBeGreaterThan(-1)
  const pickEnd = body.indexOf('async function loadBoundForm', pickStart)
  expect(pickEnd, 'pickProcess 之后必须有 loadBoundForm 边界').toBeGreaterThan(pickStart)
  const pickJs = (
    await transformWithEsbuild(body.slice(pickStart, pickEnd), 't34-start-pick.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  pickCode = `${pickJs}\nmodule.exports = { pickProcess }`

  const applyStart = body.indexOf('function applyPendingForm')
  expect(applyStart, 'start.vue 必须有 applyPendingForm').toBeGreaterThan(-1)
  const applyEnd = body.indexOf('function reconcilePendingProcess', applyStart)
  expect(applyEnd, 'applyPendingForm 之后必须有 reconcilePendingProcess').toBeGreaterThan(applyStart)
  const applyJs = (
    await transformWithEsbuild(body.slice(applyStart, applyEnd), 't37-start-apply.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  applyCode = `${applyJs}\nmodule.exports = { applyPendingForm }`

  const recStart = applyEnd
  const recEnd = body.indexOf('async function loadBoundForm', recStart)
  expect(recEnd, 'reconcilePendingProcess 之后必须有 loadBoundForm').toBeGreaterThan(recStart)
  const recJs = (
    await transformWithEsbuild(body.slice(recStart, recEnd), 't37-start-reconcile.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  reconcileCode = `${recJs}\nmodule.exports = { reconcilePendingProcess }`
})

function fakeStorage(): SyncStorage & { data: Map<string, unknown> } {
  const data = new Map<string, unknown>()
  return {
    data,
    getStorageSync: (key) => data.get(key),
    setStorageSync: (key, value) => void data.set(key, value),
    removeStorageSync: (key) => void data.delete(key),
  }
}

interface Refs {
  selectedProcessId: { value: string }
  selectedProcessName: { value: string }
  title: { value: string }
  createdWorkId: { value: string }
  submitTip: { value: string }
}

function baseRefs(): Refs {
  return {
    selectedProcessId: { value: '' },
    selectedProcessName: { value: '' },
    title: { value: '' },
    createdWorkId: { value: '' },
    submitTip: { value: '' },
  }
}

function runRestore(storage: SyncStorage, now = 2_000): Refs {
  const refs = baseRefs()
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    uni: storage,
    readPendingWorks: (s: SyncStorage) => realReadPendingWorks(s, now),
    readPendingWork: (s: SyncStorage, pid?: string) => realReadPendingWork(s, pid, now),
    ...refs,
  }
  vm.createContext(sandbox)
  new vm.Script(restoreCode).runInContext(sandbox)
  sandbox.module.exports.restorePendingWork()
  return refs
}

function runPick(
  storage: SyncStorage,
  processId: string,
  now = 2_000,
  submitting = false,
): { refs: Refs; loaded: string[]; toasts: string[] } {
  const refs = baseRefs()
  const loaded: string[] = []
  const toasts: string[] = []
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    uni: storage,
    submitting: { value: submitting },
    attachmentGate: { begin: () => 1, isLatest: () => true },
    formResolved: { value: true },
    isGeneralApproval: { value: false },
    approverId: { value: '' },
    feedback: { error: (m: string) => toasts.push(m) },
    readPendingWork: (s: SyncStorage, pid?: string) => realReadPendingWork(s, pid, now),
    values: { value: {} },
    errors: { value: {} },
    fields: { value: [] },
    groups: { value: [] },
    attachments: { value: {} },
    loadBoundForm: (id: string) => {
      loaded.push(id)
    },
    ...refs,
  }
  vm.createContext(sandbox)
  new vm.Script(pickCode).runInContext(sandbox)
  sandbox.module.exports.pickProcess({ id: processId, name: '流程 ' + processId })
  return { refs, loaded, toasts }
}

describe('start 页跨页面续作（t27/t34）', () => {
  it('进入页面恢复最近一条，并提示还有其它未完成记录', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-1', processId: 'p1', processName: '采购', title: '旧单' }, 1_000)
    savePendingWork(storage, { workId: 'work-2', processId: 'p2', processName: '报销', title: '新单' }, 1_500)
    const refs = runRestore(storage)
    expect(refs.selectedProcessId.value).toBe('p2')
    expect(refs.selectedProcessName.value).toBe('报销')
    expect(refs.title.value).toBe('新单')
    expect(refs.createdWorkId.value).toBe('work-2')
    expect(refs.submitTip.value).toContain('work-2')
    expect(refs.submitTip.value).toContain('另有 1 个流程')
  })

  it('过期记录不恢复（用户从干净的发起页开始）', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-9', processId: 'p9', processName: '采购', title: '9 月采购' }, 1_000)
    const refs = runRestore(storage, 1_000 + PENDING_WORK_TTL_MS + 1)
    expect(refs.selectedProcessId.value).toBe('')
    expect(refs.createdWorkId.value).toBe('')
    expect(storage.data.has(PENDING_WORK_KEY)).toBe(false)
  })

  it('切换流程只恢复该流程自己的槽，别的流程记录不丢（t34 多槽）', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-1', processId: 'p1', processName: '采购', title: '单 A' }, 1_000)
    savePendingWork(storage, { workId: 'work-2', processId: 'p2', processName: '报销', title: '单 B' }, 2_000)

    const first = runPick(storage, 'p1', 2_500)
    expect(first.refs.createdWorkId.value).toBe('work-1')
    expect(first.refs.title.value).toBe('单 A')
    expect(first.loaded).toEqual(['p1'])

    const second = runPick(storage, 'p2', 2_500)
    expect(second.refs.createdWorkId.value).toBe('work-2')
    expect(second.refs.title.value).toBe('单 B')
    // 切走再切回，p1 的记录仍在（不再互相覆盖）。
    const back = runPick(storage, 'p1', 2_500)
    expect(back.refs.createdWorkId.value).toBe('work-1')
  })

  it('提交在途时禁止切换流程：状态不变并给出提示（t50 F1）', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-2', processId: 'p2', processName: '报销', title: '单 B' }, 1_000)
    const { refs, loaded, toasts } = runPick(storage, 'p2', 2_000, true)
    expect(refs.selectedProcessId.value, '在途时不得切走').toBe('')
    expect(refs.createdWorkId.value).toBe('')
    expect(loaded, '不得触发新表单加载').toEqual([])
    expect(toasts.join(' ')).toContain('正在提交')
  })

  it('切到没有续作记录的流程时清空实例与标题', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-1', processId: 'p1', processName: '采购', title: '单 A' }, 1_000)
    const { refs } = runPick(storage, 'p3', 2_000)
    expect(refs.createdWorkId.value).toBe('')
    expect(refs.title.value).toBe('')
    expect(refs.submitTip.value).toBe('')
  })

  it('onLoad 在有草稿时不恢复半成品记录（草稿走自己的续作路径）', () => {
    expect(source).toMatch(/if \(!draftId\) restorePendingWork\(\)/)
  })
})

function runApply(storage: SyncStorage, fields: string[], now = 2_000): { values: { value: Record<string, string> }; attachments: { value: Record<string, Array<{ id: string; name: string }>> }; tip: { value: string } } {
  const values = { value: { f2: '默认值' } as Record<string, string> }
  const attachments = { value: {} as Record<string, Array<{ id: string; name: string }>> }
  const tip = { value: '' }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    uni: storage,
    readPendingWork: (s: SyncStorage, pid?: string) => realReadPendingWork(s, pid, now),
    selectedProcessId: { value: 'process-1' },
    fields: { value: fields.map((key) => ({ key })) },
    values,
    attachments,
    submitTip: tip,
  }
  vm.createContext(sandbox)
  new vm.Script(applyCode).runInContext(sandbox)
  sandbox.module.exports.applyPendingForm()
  return { values, attachments, tip }
}

describe('start 续作表单值恢复（t37）', () => {
  it('只叠加表单声明过的字段与附件，陈旧键不进 payload', () => {
    const storage = fakeStorage()
    savePendingWork(
      storage,
      {
        workId: 'work-1',
        processId: 'process-1',
        processName: '报销',
        title: '单',
        values: { f1: '已填值', stale: '旧字段' },
        attachments: { f1: [{ id: 'att-1', name: '发票.pdf' }] },
      },
      1_000,
    )
    const out = runApply(storage, ['f1', 'f2'])
    expect(out.values.value).toEqual({ f2: '默认值', f1: '已填值' })
    expect(out.values.value.stale).toBeUndefined()
    expect(out.attachments.value.f1).toEqual([{ id: 'att-1', name: '发票.pdf' }])
    expect(out.tip.value).toContain('已恢复')
    expect(out.tip.value).toContain('work-1')
  })

  it('没有可恢复内容时明确要求重新填写，不静默空白保存', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-1', processId: 'process-1', processName: '报销', title: '单' }, 1_000)
    const out = runApply(storage, ['f1'])
    expect(out.values.value).toEqual({ f2: '默认值' })
    expect(out.tip.value).toContain('重新填写')
  })

  it('没有续作记录时不动表单与提示', () => {
    const out = runApply(fakeStorage(), ['f1'])
    expect(out.values.value).toEqual({ f2: '默认值' })
    expect(out.tip.value).toBe('')
  })

  it('loadBoundForm 在初始值之后调用 applyPendingForm（防 helper 变死代码）', () => {
    const fn = source.slice(source.indexOf('async function loadBoundForm'), source.indexOf('async function submit'))
    expect(fn.indexOf('values.value = initialValues(form.fields)')).toBeLessThan(fn.indexOf('applyPendingForm()'))
  })
})

function runReconcile(
  storage: SyncStorage,
  opts: { processId?: string; processes?: string[]; processError?: string } = {},
): { refs: Record<string, { value: string }>; dropped: string[] } {
  const refs = {
    selectedProcessId: { value: opts.processId ?? 'process-1' },
    selectedProcessName: { value: '报销' },
    title: { value: '标题' },
    createdWorkId: { value: 'work-1' },
    submitTip: { value: '' },
  }
  const dropped: string[] = []
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    processes: { value: (opts.processes ?? []).map((id) => ({ id })) },
    processError: { value: opts.processError ?? '' },
    dropPendingWork: (pid?: string) => {
      dropped.push(String(pid))
      clearPendingWork(storage, pid, 2_000)
    },
    ...refs,
  }
  vm.createContext(sandbox)
  new vm.Script(reconcileCode).runInContext(sandbox)
  sandbox.module.exports.reconcilePendingProcess()
  return { refs, dropped }
}

describe('start 失效流程重选（t37）', () => {
  it('流程仍可发起时不动续作状态', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-1', processId: 'process-1', processName: '报销', title: '标题' }, 1_000)
    const { refs, dropped } = runReconcile(storage, { processes: ['process-1'] })
    expect(refs.createdWorkId.value).toBe('work-1')
    expect(refs.selectedProcessId.value).toBe('process-1')
    expect(dropped).toEqual([])
  })

  it('流程已不可发起时：清选择与实例、删该续作记录，并提示另选流程', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-1', processId: 'process-1', processName: '报销', title: '标题' }, 1_000)
    const { refs, dropped } = runReconcile(storage, { processes: ['process-2'] })
    expect(refs.createdWorkId.value).toBe('')
    expect(refs.selectedProcessId.value).toBe('')
    expect(refs.title.value).toBe('')
    expect(dropped).toEqual(['process-1'])
    expect(storage.data.has(PENDING_WORK_KEY)).toBe(false)
    expect(refs.submitTip.value).toContain('重新选择流程')
  })

    it('列表加载失败时不误判（保留记录，等下次进入）', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-1', processId: 'process-1', processName: '报销', title: '标题' }, 1_000)
    const { refs, dropped } = runReconcile(storage, { processes: [], processError: '网络错误' })
    expect(refs.selectedProcessId.value).toBe('process-1')
    expect(dropped).toEqual([])
    expect(storage.data.has(PENDING_WORK_KEY)).toBe(true)
  })

  it('onLoad 在流程列表加载后调用 reconcilePendingProcess（接线守卫）', () => {
    const fn = source.slice(source.indexOf('onLoad(async'), source.indexOf('async function loadProcesses'))
    expect(fn.indexOf('await loadProcesses()')).toBeGreaterThan(-1)
    expect(fn.indexOf('await loadProcesses()')).toBeLessThan(fn.indexOf('reconcilePendingProcess()'))
  })
})
