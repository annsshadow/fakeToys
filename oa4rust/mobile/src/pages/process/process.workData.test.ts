// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t46 · 审批详情必须展示申请人填写的表单数据。
 *
 * 业务缺口：openDetail() 只拉附件 / 流转记录 / 工作日志，从不拉 x_data；审批人看不到
 * 申请内容就要通过或驳回。services 里的 processApi.workData（GET
 * /processplatform/assemble/surface/data/work/{workId}）因此 0 引用。
 * 复现：审批 → 打开任意待办详情 → 只有状态/应用名/附件/记录，没有表单内容。
 *
 * 沿用本包约定：node 环境不挂载 .vue，抽取真实 openDetail() 片段在 vm 里驱动。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'
import { createLatestGate } from '@/utils/latest'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'process.vue'), 'utf8')

let code = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('async function openDetail')
  expect(start, 'process.vue 必须有 openDetail').toBeGreaterThan(-1)
  const end = body.indexOf('function retryDetail', start)
  expect(end, 'openDetail 之后必须有 retryDetail 边界').toBeGreaterThan(start)
  const js = (
    await transformWithEsbuild(body.slice(start, end), 't46-process.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  code = `${js}\nmodule.exports = { openDetail }`
})

interface Harness {
  openDetail: (row: Record<string, unknown>, i: number) => Promise<void>
  calls: { workData: string[] }
  detailData: { value: Record<string, unknown> }
  detailError: { value: string }
  detailAttachments: { value: unknown[] }
}

function run(opts: { workData?: () => Promise<unknown>; attachments?: () => Promise<unknown> } = {}): Harness {
  const calls = { workData: [] as string[] }
  const h = {
    detailData: { value: {} as Record<string, unknown> },
    detailError: { value: '' },
    detailAttachments: { value: [] as unknown[] },
  }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    Error,
    Promise,
    ...h,
    detailOpen: { value: false },
    detailTitle: { value: '' },
    detailTarget: { value: null },
    detailLoading: { value: false },
    detailRecords: { value: [] },
    detailWorklogs: { value: [] },
    detailGate: createLatestGate(),
    titleOf: () => '标题',
    workIdOf: (row: Record<string, unknown>) => row.work || row.id,
    describeLoadError: (label: string, e: unknown) => label + '：' + (e instanceof Error ? e.message : String(e)),
    processApi: {
      attachments: () => (opts.attachments ? opts.attachments() : Promise.resolve({ data: [{ id: 'att-1' }] })),
      records: () => Promise.resolve({ data: [{ id: 'rec-1' }] }),
      worklogs: () => Promise.resolve({ data: [{ id: 'log-1' }] }),
      workData: (workId: string) => {
        calls.workData.push(workId)
        return opts.workData ? opts.workData() : Promise.resolve({ data: { 金额: '100', 事由: '出差' } })
      },
    },
  }
  vm.createContext(sandbox)
  new vm.Script(code).runInContext(sandbox)
  return { openDetail: sandbox.module.exports.openDetail, calls, ...h }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}

describe('审批详情展示表单数据（t46）', () => {
  it('打开详情即按 work id 拉取并保存表单数据', async () => {
    const h = run()
    const task = h.openDetail({ work: 'work-7', id: 'task-1' }, 0)
    await flush()
    await task
    expect(h.calls.workData).toEqual(['work-7'])
    expect(h.detailData.value).toEqual({ 金额: '100', 事由: '出差' })
  })

  it('表单数据失败不拖垮其它分区，且错误可见', async () => {
    const h = run({ workData: () => Promise.reject(new Error('500')) })
    await h.openDetail({ work: 'work-7', id: 'task-1' }, 0)
    expect(h.detailAttachments.value.length).toBe(1)
    expect(h.detailError.value).toContain('表单数据加载失败')
    expect(h.detailData.value).toEqual({})
  })
})
