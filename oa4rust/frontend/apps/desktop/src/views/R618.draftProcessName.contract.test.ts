// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R618 草稿箱流程名可读性（t243）：真机 /approval/draft 的「流程名：seed-approval-flow」机器键直出。
 * 展示语义须与 t234/t236/t239 完全一致：
 * trim + 小写查表（seed-approval-flow→审批流程），空串/null/undefined→破折号，未知非空与中文原值原样。
 * 正向全部走真实视图 DOM 挂载；接线断言用容忍空白/引号的正则；反证改真实源文件实跑判红、SHA 还原。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

vi.mock('vue-router', () => ({ useRouter: () => ({ push: () => {} }) }))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => { try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false } })
    return { data, error, isLoading, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

const V = resolve(import.meta.dirname, './DraftBoxView.vue')
const SRC = readFileSync(V, 'utf8')

const DRAFT_PATH = '/processplatform/assemble/surface/draft/list/my/paging/1/size/20'
const ROWS = [
  { id: 'd-seed', title: '机器键草稿', processName: 'seed-approval-flow', createTime: '2026-12-10 09:44:13.727996+08', status: 'draft' },
  { id: 'd-empty', title: '空流程草稿', processName: '', createTime: '2026-12-10 09:45', status: 'draft' },
  { id: 'd-missing', title: '缺流程草稿', createTime: '2026-12-10 09:46', status: 'started' },
  { id: 'd-null', title: '空值流程草稿', processName: null as unknown as string, createTime: '2026-12-10 09:47', status: 'draft' },
  { id: 'd-unknown', title: '未知流程草稿', processName: 'custom-process', createTime: '2026-12-10 09:48', status: 'draft' },
  { id: 'd-chinese', title: '中文流程草稿', processName: '费用报销流程', createTime: '2026-12-10 09:49', status: 'draft' },
  { id: 'd-xalias', title: '别名草稿', xprocessName: '备用审批流程', createTime: '2026-12-10 09:50', status: 'draft' },
]
let draftResponse: unknown[] = ROWS
const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      calls.push({ verb: 'get', path })
      if (path === DRAFT_PATH) return { data: draftResponse, count: draftResponse.length }
      return { data: {} }
    }),
    post: vi.fn(async (path: string) => {
      calls.push({ verb: 'post', path })
      if (path === DRAFT_PATH) return { data: draftResponse, count: draftResponse.length }
      return { data: [] }
    }),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  extractErrorMessage: (r: unknown) => String((r as { message?: string })?.message ?? ''),
}))

async function mountBox() {
  const { default: View } = await import('./DraftBoxView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }
function rowByTitle(host: HTMLElement, title: string): HTMLElement {
  const rows = [...host.querySelectorAll('tbody tr')] as HTMLElement[]
  const row = rows.find((r) => (r.querySelector('td')?.textContent ?? '').includes(title))
  if (!row) throw new Error('行未渲染：' + title)
  return row
}
function processCell(host: HTMLElement, title: string): string {
  const row = rowByTitle(host, title)
  return (row.querySelectorAll('td')[1]?.textContent ?? '').trim()
}

// 模板接线用容忍空白/引号的正则：格式（空格、单双引号）变化不应判红，语义变化才判红。
const TPL_WRAP_RE = /<template\s+#cell-processName\s*=\s*["']\s*\{\s*row\s*\}\s*["']\s*>\s*\{\{\s*displayDraftProcessName\s*\(\s*draftProcessName\s*\(\s*row\s*\)\s*\)\s*\}\}\s*<\/template>/
const TPL_BARE_RE = /<template\s+#cell-processName\s*=\s*["']\s*\{\s*row\s*\}\s*["']\s*>\s*\{\{\s*draftProcessName\s*\(\s*row\s*\)\s*\}\}\s*<\/template>/

describe('R618 草稿箱流程名可读：正向（真实视图挂载）', () => {
  beforeEach(() => { calls.length = 0; draftResponse = ROWS })

  it('① 真机形状 seed-approval-flow 渲染为「审批流程」，机器键不再直出，其余列照常', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(calls.some((c) => c.verb === 'get' && c.path === DRAFT_PATH), '未调草稿真端点').toBe(true)
    const row = rowByTitle(host, '机器键草稿')
    expect(processCell(host, '机器键草稿')).toBe('审批流程')
    expect(row.textContent ?? '', '机器键仍直出').not.toContain('seed-approval-flow')
    expect(row.textContent ?? '', '标题列被牵连').toContain('机器键草稿')
    expect(row.textContent ?? '', '创建时间列被牵连').toContain('2026-12-10 09:44')
    expect(row.textContent ?? '', '状态列被牵连').toContain('草稿')
    app.unmount(); host.remove()
  })

  it('② 空串流程名回落「—」', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '空流程草稿')).toBe('—')
    app.unmount(); host.remove()
  })

  it('③ 缺失流程名回落「—」', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '缺流程草稿')).toBe('—')
    app.unmount(); host.remove()
  })

  it('④ null 流程名回落「—」', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '空值流程草稿')).toBe('—')
    app.unmount(); host.remove()
  })

  it('⑤ 未知非空值原样保留', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '未知流程草稿')).toBe('custom-process')
    app.unmount(); host.remove()
  })

  it('⑥ 中文原值原样保留', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '中文流程草稿')).toBe('费用报销流程')
    app.unmount(); host.remove()
  })

  it('⑦ 仅 xprocessName 别名时回退为流程名（字段优先级，原源码断言改真 DOM）', async () => {
    const { host, app } = await mountBox(); await flush()
    expect(processCell(host, '别名草稿')).toBe('备用审批流程')
    app.unmount(); host.remove()
  })
})

describe('R618 草稿箱流程名可读：模板接线（容忍空白/引号）', () => {
  it('⑧ 模板用 displayDraftProcessName(draftProcessName(row)) 包装', () => {
    expect(SRC).toMatch(TPL_WRAP_RE)
  })
  it('⑨ 模板不回退为裸 draftProcessName(row)', () => {
    expect(SRC).not.toMatch(TPL_BARE_RE)
  })
})
