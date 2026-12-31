// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/** #680 草稿附件恢复、#684 上传切换竞态、#686 共享表单默认值（真函数体执行）。 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'StartProcessView.vue'), 'utf8')
const setup = src.slice(src.indexOf('<script setup lang="ts">'), src.indexOf('</script>'))

function slice(startMarker: string, endMarker: string): string {
  const a = setup.indexOf(startMarker)
  const b = setup.indexOf(endMarker, a + startMarker.length)
  expect(a, '缺少 ' + startMarker).toBeGreaterThan(-1)
  expect(b, '缺少 ' + endMarker).toBeGreaterThan(a)
  return setup.slice(a, b)
}

let compiled = ''
beforeEach(async () => {
  const code = [
    slice('function attachmentsFromValues', 'function removeAttachment'),
    slice('function pickProcess', '/** 工作单已创建后的成功收尾'),
    slice('function applyDraftToForm', 'async function saveDraft'),
  ].join('\n')
  const js = (await transformWithEsbuild(code, 'start-flow.ts', { loader: 'ts', format: 'cjs', target: 'es2022' })).code
  compiled = js + '\nmodule.exports = { attachmentsFromValues, uploadAttachment, pickProcess, applyDraftToForm }'
})

function makeSandbox(overrides: Record<string, any> = {}): Record<string, any> {
  const sandbox: Record<string, any> = {
    exports: {}, module: { exports: {} }, Error, Promise, FormData, String, Number, Object, Array,
    selectedProcessId: { value: 'A' },
    selectedProcessName: { value: '流程 A' },
    title: { value: '' },
    approver: { value: [] },
    submissionKey: '',
    values: { value: {} },
    errors: { value: {} },
    attachments: { value: {} },
    uploadingKey: { value: '' },
    formGeneration: 1,
    launchCommitted: { value: false },
    submitting: { value: false },
    savingDraft: { value: false },
    submitError: { value: '' },
    submitNotice: { value: '' },
    draftValues: { value: null },
    draftForm: { value: null },
    definition: { value: null },
    processes: { value: [] },
    attachmentModules: { value: [{ id: 'm1', type: 'attachment', name: 'proof' }] },
    fieldKey: (m: any) => String(m.name || m.key || m.id),
    initialFormValues: (def: any) => Object.fromEntries(Object.entries(def?.moduleList ?? {}).map(([k, v]: any) => [k, v.defaultValue ?? ''])),
    describeFailure: (prefix: string, e: any) => prefix + ':' + String(e?.message ?? e),
    contentCenterService: { uploadFile: async () => ({ data: { id: 'f3', name: 'f3.png' } }) },
    ...overrides,
  }
  vm.createContext(sandbox)
  new vm.Script(compiled).runInContext(sandbox)
  return sandbox
}

describe('StartProcessView #680/#684/#686', () => {
  it('#680 草稿附件列表还原并在追加上传后保留全部 ID', async () => {
    const def = { moduleList: { m1: { id: 'm1', type: 'attachment', name: 'proof' } }, layouts: { desktop: { root: ['m1'] }, mobile: { root: ['m1'] } } }
    const s = makeSandbox({
      definition: { value: def },
      draftForm: { value: { title: '草稿', data: { proof: 'f1,f2' } } },
    })
    s.module.exports.applyDraftToForm()
    expect(s.attachments.value.proof).toEqual([{ id: 'f1', name: 'f1' }, { id: 'f2', name: 'f2' }])
    expect(s.values.value.proof).toBe('f1,f2')
    const input = { files: [{ name: 'f3.png' }], value: 'x' }
    await s.module.exports.uploadAttachment({ id: 'm1', type: 'attachment', name: 'proof' }, { target: input })
    expect(s.values.value.proof).toBe('f1,f2,f3')
  })

  it('#684 上传 A 期间切换到 B，旧上传成功不污染 B 的附件与表单值', async () => {
    let release!: (v: unknown) => void
    const gate = new Promise((r) => { release = r })
    const s = makeSandbox({
      processes: { value: [{ id: 'A', displayName: '流程 A', form: 'F' }, { id: 'B', displayName: '流程 B', form: 'F' }] },
      contentCenterService: { uploadFile: async () => { await gate; return { data: { id: 'a-file', name: 'a.png' } } } },
    })
    const pending = s.module.exports.uploadAttachment({ id: 'm1', type: 'attachment', name: 'proof' }, { target: { files: [{ name: 'a.png' }], value: '' } })
    // 真实调用 pickProcess 切换到流程 B（递增序号 + 清空状态）。
    s.module.exports.pickProcess(s.processes.value[1])
    release({ data: { id: 'a-file', name: 'a.png' } })
    await pending
    expect(s.attachments.value).toEqual({})
    expect(s.values.value).toEqual({})
    expect(s.uploadingKey.value).toBe('')
  })

  it('#686 两流程复用同一表单 F 时切换仍恢复默认值', () => {
    const def = { moduleList: { cost: { id: 'cost', type: 'text', name: 'cost', defaultValue: '默认值' } }, layouts: { desktop: { root: ['cost'] }, mobile: { root: ['cost'] } } }
    const s = makeSandbox({
      processes: { value: [{ id: 'A', displayName: '流程 A', form: 'F' }, { id: 'B', displayName: '流程 B', form: 'F' }] },
      definition: { value: def },
      selectedProcessId: { value: 'A' },
    })
    s.values.value = { cost: '手动改过' }
    s.module.exports.pickProcess(s.processes.value[1])
    expect(s.selectedProcessId.value).toBe('B')
    expect(s.values.value).toEqual({ cost: '默认值' })
  })
})
