// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R569：账号管理页的登录账号列表必须用后端的「从头」游标哨兵 '-'（/person/list/-/next/100）。
 * 传 'id' 会被后端当作分页游标（unique_id > 'id'），字典序 ≤ 'id' 的账号（如 admin、e2e_test）恒被丢弃。
 * 同时守护分页诚实话术（t425）：加载提示只在有数据时出现（am-paging-note），
 * 「加载更多」只在 hasMore 时出现（am-load-more）——不再静默截断。
 * 反证：门面端点改回 'id'、分页提示改成无条件渲染、分页提示被删除，本契约都必须红。
 */
import { readFileSync, readdirSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string }>,
  users: [] as Record<string, unknown>[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path === '/person/list/-/next/100') return Promise.resolve({ data: H.users })
      return Promise.resolve({ data: [] })
    },
    post: () => Promise.resolve({ data: null }),
    put: () => Promise.resolve({ data: [] }),
    delete: () => Promise.resolve({ data: [] }),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => { try { data.value = await opts.queryFn() } catch (e) { error.value = e } finally { isLoading.value = false } }
    Promise.resolve().then(run)
    return { data, error, isLoading, refetch: () => { isLoading.value = true; return run() } }
  },
}))

const VIEW = resolve(import.meta.dirname, './AccountManagementView.vue')
const FACADE = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const FRONTEND_ROOT = resolve(import.meta.dirname, '../../../..')
const SRC = readFileSync(VIEW, 'utf8')
const FACADE_SRC = readFileSync(FACADE, 'utf8')

// 旧字面量用拼接构造：本文件自身也在②的全仓扫描范围内，不能命中。
const OLD_ENDPOINT = '/person/list/' + 'id/next/100'
const NEW_ENDPOINT = '/person/list/-/next/100'
const PAGE_CAP_COPY = '列表按登录账号唯一标识升序，单页最多返回 100 个账号。'
const PAGING_TESTID = 'data-testid="am-paging-note"'
const PAGING_COND = 'v-if="accounts.length > 0"'
const LOAD_MORE_TESTID = 'data-testid="am-load-more"'

function facadeEndpoint(source: string): string {
  const m = /listLoginAccounts:\s*\(\)\s*=>\s*guardEnvelope\(api\.get\('([^']+)'\)\)/.exec(source)
  if (!m) throw new Error('门面缺少 listLoginAccounts 端点')
  return m[1]
}
function guardFacade(source: string): string {
  const got = facadeEndpoint(source)
  return got === NEW_ENDPOINT ? '' : '门面端点不是 ' + NEW_ENDPOINT + '：' + got
}
function sourceFiles(dir: string, out: string[] = []): string[] {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'node_modules' || entry.name === 'dist' || entry.name === '.git') continue
    const full = resolve(dir, entry.name)
    if (entry.isDirectory()) sourceFiles(full, out)
    else if (/\.(ts|vue|md|json|css|html)$/.test(entry.name)) out.push(full)
  }
  return out
}
function filesWith(needle: string): string[] {
  return sourceFiles(FRONTEND_ROOT)
    .filter((f) => readFileSync(f, 'utf8').includes(needle))
    .map((f) => f.slice(FRONTEND_ROOT.length + 1).replace(/\\/g, '/'))
}
function guardNoOldEndpoint(): string {
  const hits = filesWith(OLD_ENDPOINT)
  return hits.length ? '仍有文件写死 ' + OLD_ENDPOINT + '：' + hits.join(', ') : ''
}
function pagingLine(source: string): string {
  const line = source.split('\n').find((l) => l.includes(PAGING_TESTID))
  if (!line) throw new Error('缺少分页提示节点 am-paging-note')
  return line
}
function guardPaging(source: string): string {
  return pagingLine(source).includes(PAGING_COND) ? '' : '分页提示未绑定 accounts.length > 0'
}
function guardLoadMoreGated(source: string): string {
  const i = source.indexOf(LOAD_MORE_TESTID)
  if (i < 0) throw new Error('缺少「加载更多」按钮 am-load-more')
  // 按钮必须挂在 v-if="hasMore" 的分支里（往前 200 字符内能找到）。
  return source.slice(Math.max(0, i - 200), i).includes('v-if="hasMore"') ? '' : '「加载更多」未绑定 hasMore'
}

const GUARDS: Array<{ id: string; run: () => string }> = [
  { id: '①门面端点使用从头哨兵', run: () => guardFacade(FACADE_SRC) },
  { id: '②全仓前端不再出现旧游标端点', run: guardNoOldEndpoint },
  { id: '③概览说明写明单页上限', run: () => (SRC.includes(PAGE_CAP_COPY) ? '' : '概览说明缺少「' + PAGE_CAP_COPY + '」') },
  { id: '④分页提示只在有数据时出现', run: () => guardPaging(SRC) },
  { id: '⑤加载更多只在 hasMore 时出现', run: () => guardLoadMoreGated(SRC) },
]
function failuresOf(): string[] {
  return GUARDS.map((g) => ({ id: g.id, reason: g.run() })).filter((g) => g.reason).map((g) => g.id + '：' + g.reason)
}

async function settle(rounds = 100): Promise<void> { for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() } }
async function mountView() {
  const { default: View } = await import('./AccountManagementView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return { host, app }
}
function rows(n: number): Record<string, unknown>[] {
  return Array.from({ length: n }, (_, i) => ({ id: 'u-' + i, uniqueId: 'acc' + i, name: '用户' + i, mobile: '1380000' + String(i).padStart(4, '0'), email: 'u' + i + '@example.test', locked: i % 2 === 1 }))
}

describe('R569 账号列表游标与单页上限提示', () => {
  beforeEach(() => { H.calls.length = 0; H.users = [] })

  it('基线：四条源码守卫全部通过', () => {
    expect(failuresOf()).toEqual([])
  })

  it('①门面 listLoginAccounts 端点字面量为 /person/list/-/next/100', () => {
    expect(facadeEndpoint(FACADE_SRC)).toBe(NEW_ENDPOINT)
    expect(FACADE_SRC).not.toContain(OLD_ENDPOINT)
  })

  it('②全仓前端不再出现旧游标端点 ' + OLD_ENDPOINT, () => {
    expect(filesWith(OLD_ENDPOINT)).toEqual([])
  })

  it('③概览说明写明单页上限', () => {
    expect(SRC).toContain(PAGE_CAP_COPY)
  })

  it('④运行时：- 端点被真实调用一次（100 行数据）', async () => {
    H.users = rows(100)
    const { host, app } = await mountView()
    expect(H.calls.filter((c) => c.method === 'get' && c.path === NEW_ENDPOINT)).toHaveLength(1)
    expect(H.calls.filter((c) => c.path === OLD_ENDPOINT)).toHaveLength(0)
    expect(host.querySelector('[data-testid="am-list"]')).not.toBeNull()
    app.unmount(); host.remove()
  })

  it('⑤16 行时全部渲染，含 admin 与 e2e_test', async () => {
    H.users = rows(14).concat([
      { id: 'admin', uniqueId: 'admin', name: '管理员', mobile: '', email: '', locked: false },
      { id: 'e2e', uniqueId: 'e2e_test', name: 'E2E 测试账号', mobile: '', email: '', locked: false },
    ])
    const { host, app } = await mountView()
    const text = host.textContent ?? ''
    expect(text).toContain('管理员')
    expect(text).toContain('E2E 测试账号')
    expect(host.querySelectorAll('[data-testid="am-list"] .o2-table-row').length).toBe(16)
    app.unmount(); host.remove()
  })

  it('⑥分页提示：100 行时显示已加载数且给出「加载更多」，14 行时只显示已加载数', async () => {
    H.users = rows(100)
    const first = await mountView()
    const note = first.host.querySelector('[data-testid="am-paging-note"]')
    expect(note?.textContent ?? '').toContain('已从服务端加载 100')
    expect(first.host.querySelector('[data-testid="am-load-more"]')).not.toBeNull()
    first.app.unmount(); first.host.remove()
    H.calls.length = 0
    H.users = rows(14)
    const second = await mountView()
    expect(second.host.querySelector('[data-testid="am-paging-note"]')?.textContent ?? '').toContain('已从服务端加载 14')
    expect(second.host.querySelector('[data-testid="am-load-more"]')).toBeNull()
    second.app.unmount(); second.host.remove()
  })

  it('⑦反证：门面端点改回 id → 守卫①红', () => {
    expect(guardFacade(FACADE_SRC)).toBe('')
    const mutated = FACADE_SRC.replace(NEW_ENDPOINT, OLD_ENDPOINT)
    expect(mutated).not.toBe(FACADE_SRC)
    expect(guardFacade(mutated)).toBe('门面端点不是 ' + NEW_ENDPOINT + '：' + OLD_ENDPOINT)
  })

  it('⑧反证：分页提示改成无条件渲染 → 守卫④红', () => {
    expect(guardPaging(SRC)).toBe('')
    const mutated = SRC.replace(PAGING_COND, '')
    expect(mutated).not.toBe(SRC)
    expect(guardPaging(mutated)).toBe('分页提示未绑定 accounts.length > 0')
  })

  it('⑨反证：分页提示被删除 → 守卫④红', () => {
    const mutated = SRC.split('\n').filter((l) => !l.includes(PAGING_TESTID)).join('\n')
    expect(mutated).not.toBe(SRC)
    expect(() => guardPaging(mutated)).toThrow('缺少分页提示节点 am-paging-note')
  })
})
