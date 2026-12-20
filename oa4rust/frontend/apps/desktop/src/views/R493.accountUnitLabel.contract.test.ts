// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R493：账号管理「部门」列必须把 unitId 映射成单位名称，映射取不到才回退 id。
 * 反证：把 unitLabel 的回退分支改回 '—'、或把部门列改回直出 unitId，本测试必红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => { try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false } })
    return { data, error, isLoading, refetch: () => {} }
  },
}))

const V = resolve(import.meta.dirname, './AccountManagementView.vue')
const src = readFileSync(V, 'utf8')

const PEOPLE = [
  { id: 'u-1', name: '张三', mobile: '13800000001', email: 'zhang@example.test', unitId: 'd-1' },
  { id: 'u-2', name: '李四', mobile: '13800000002', email: 'li@example.test', unitId: 'd-9' },
]
let unitTree: unknown = [{ id: 'd-1', name: '研发部', children: [] }]
let unitFail = false
const calls: string[] = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      calls.push(path)
      if (path === '/person/list/-/next/100') return { data: PEOPLE }
      if (path === '/departments/tree') { if (unitFail) throw new Error('单位服务不可用'); return { data: unitTree } }
      return { data: [] }
    }),
    post: vi.fn(async () => ({ data: null })),
    put: vi.fn(async () => ({ data: [] })),
    delete: vi.fn(async () => ({ data: [] })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

function unitLabelBody(source: string): string {
  const m = /function unitLabel\(row: Row\): string \{([^\n]*)\}/.exec(source)
  if (!m) throw new Error('缺少 unitLabel 映射函数')
  return m[1]
}
function unitLabelViolations(source: string): string[] {
  const found: string[] = []
  if (source.includes("String(row.unitId ?? '—')")) found.push('部门列仍直出 unitId')
  let body: string
  try { body = unitLabelBody(source) } catch (e) { found.push((e as Error).message); return found }
  if (!/unitNames\.value\.get\(id\)/.test(body)) found.push('unitLabel 未使用单位名映射')
  if (!/\?\?\s*id/.test(body)) found.push('unitLabel 缺少 id 回退分支')
  return found
}

async function mountAccounts() {
  const { default: View } = await import('./AccountManagementView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function flush() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }

describe('R493 账号管理部门列：unitId → 单位名称', () => {
  beforeEach(() => { calls.length = 0; unitTree = [{ id: 'd-1', name: '研发部', children: [] }]; unitFail = false })

  it('①源码不再直出 unitId，且 unitLabel 有映射与 id 回退', () => {
    expect(unitLabelViolations(src)).toEqual([])
  })

  it('②反证：回退分支改回直出或部门列恢复直出时断言必红', () => {
    const noFallback = src.replace(/unitNames\.value\.get\(id\) \?\? id/, "unitNames.value.get(id) ?? '—'")
    expect(noFallback).not.toBe(src)
    expect(unitLabelViolations(noFallback)).not.toEqual([])
    const direct = src.replace('{{ unitLabel(row) }}', "{{ String(row.unitId ?? '—') }}")
    expect(direct).not.toBe(src)
    expect(unitLabelViolations(direct)).not.toEqual([])
  })

  it('③运行时：已知 unitId 显示单位名称，未知 unitId 回退 id', async () => {
    const { host, app } = await mountAccounts()
    await flush()
    const text = host.textContent ?? ''
    expect(text, '未显示单位名称').toContain(normSrc('研发部'))
    expect(text, '未知单位未回退 id').toContain(normSrc('d-9'))
    expect(text, '已知单位不应再显示 id').not.toContain(normSrc('d-1'))
    app.unmount(); host.remove()
  })

  it('④运行时：单位名列表加载失败时回退 id、页面不崩且留痕', async () => {
    unitFail = true
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
    const { host, app } = await mountAccounts()
    await flush()
    const text = host.textContent ?? ''
    expect(normSrc(text)).toContain(normSrc('张三'))
    expect(normSrc(text)).toContain(normSrc('d-1'))
    expect(warn.mock.calls.some((c) => String(c[0]).includes('单位名列表加载失败')), '失败未留痕').toBe(true)
    app.unmount(); host.remove(); warn.mockRestore()
  })
})
