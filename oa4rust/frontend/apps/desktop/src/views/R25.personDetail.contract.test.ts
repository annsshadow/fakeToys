// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R25 P3-02 人员详情深链契约：/org/person/:id 去 redirect 空壳。
 * 三分区叙事：基本信息 → 身份与角色 → 返回通讯录；id 域一致按名走门面取数。
 *
 * t914：原先读 `PersonDetailView.vue` 源码的断言改为**真挂载**（沿用 PersonDetailView.email 的 harness）：
 * 分区顺序、按名字段真值、三列表、四态与刷新/返回交互、路由 id 直达门面。
 * 两类**不存在性**源码守卫保留并写理由（jsdom 证不了「源码没写」）：
 * 分区内禁 split/parts 位置拆分；视图禁直连 api 字面量。
 * main.ts 路由断言保留源码判据（main.ts 有启动副作用，不可 import）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'
import { textOrDash } from '../utils/display'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'PersonDetailView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const src = () => readFileSync(VIEW, 'utf8')

const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
  loading: false,
  queryReject: '',
  refetchCalls: 0,
  calls: [] as Array<{ verb: string; path: string }>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      return Promise.resolve({ data: {}, type: 'success' })
    },
    post: (path: string) => {
      H.calls.push({ verb: 'post', path })
      return Promise.resolve({ data: H.detail, type: 'success' })
    },
    put: (path: string) => {
      H.calls.push({ verb: 'put', path })
      return Promise.resolve({ data: {}, type: 'success' })
    },
    delete: (path: string) => {
      H.calls.push({ verb: 'delete', path })
      return Promise.resolve({ data: {} })
    },
  },
  useSession: () => ({ state: { user: { name: '员工', roles: [] } } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<unknown>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(Boolean(H.loading))
    if (!H.loading) {
      Promise.resolve()
        .then(() => (H.queryReject ? Promise.reject(new Error(H.queryReject)) : opts.queryFn()))
        .then((value: unknown) => {
          data.value = value
        })
        .catch((e: unknown) => {
          error.value = e
        })
        .finally(() => {
          isLoading.value = false
        })
    }
    return {
      data,
      error,
      isLoading,
      refetch: () => {
        H.refetchCalls += 1
        return Promise.resolve()
      },
    }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'p-1' } }),
}))

async function mountView(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: View } = await import('./PersonDetailView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

const regions = (host: HTMLElement): Array<[string, HTMLElement]> =>
  Array.from(host.querySelectorAll('[role="region"]')).map((node) => [
    node.getAttribute('aria-label') ?? '',
    node as HTMLElement,
  ])

function ddOf(host: HTMLElement, label: string): string {
  const dt = Array.from(host.querySelectorAll('dt')).find((n) => (n.textContent ?? '').trim() === label)
  if (!dt) throw new Error('缺少字段行 ' + label)
  return (dt.nextElementSibling?.textContent ?? '').trim()
}

beforeEach(() => {
  H.detail = {}
  H.loading = false
  H.queryReject = ''
  H.refetchCalls = 0
  H.calls = []
  document.body.innerHTML = ''
})

describe('R25 人员详情深链视图（挂载行为）', () => {
  it('三分区语义锚点存在且顺序正确（基本信息 → 身份与角色 → 返回通讯录）', async () => {
    H.detail = { name: '甲' }
    const { host, unmount } = await mountView()
    try {
      const labels = regions(host).map(([label]) => label)
      expect(labels.slice(0, 3)).toEqual(['基本信息', '身份与角色', '返回通讯录'])
      expect(host.querySelector('[data-testid="person-detail-view"]')).not.toBeNull()
    } finally {
      unmount()
    }
  })

  it('基本信息按名取自门面数据并渲染真值', async () => {
    H.detail = {
      name: '张工', userName: 'zhang', credential: 'cred-1', person: 'u-1',
      unitName: '研发部', unit: 'unit-1', cell: '13800000000', phone: '010-1',
      email: 'zhang@example.test',
    }
    const { host, unmount } = await mountView()
    try {
      expect(ddOf(host, '姓名')).toBe('张工')
      expect(ddOf(host, '账号')).toBe('u-1')
      expect(ddOf(host, '部门')).toBe('研发部')
      expect(ddOf(host, '手机号')).toBe('13800000000')
      expect(ddOf(host, '邮箱')).toBe('zhang@example.test')
    } finally {
      unmount()
    }
    // 不存在性守卫（保留源码判据）：分区内不得用 split/parts 位置拆分
    const basic = src().slice(src().indexOf('basic-section'), src().indexOf('identity-section'))
    expect(basic).not.toMatch(/\.split\(|parts\[\d+\]/)
    expect(textOrDash(''), '空串必须回退占位').toBe('—')
    expect(textOrDash('   '), '全空白必须回退占位').toBe('—')
  })

  it('身份与角色分区渲染三列表真值，非空壳', async () => {
    H.detail = { name: '甲', identityList: ['员工', '主管'], roleList: ['管理员'], unitList: ['研发部'] }
    const { host, unmount } = await mountView()
    try {
      expect(ddOf(host, '身份')).toBe('员工、主管')
      expect(ddOf(host, '角色')).toBe('管理员')
      expect(ddOf(host, '所属组织')).toBe('研发部')
      const identity = regions(host).find(([label]) => label === '身份与角色')?.[1]
      expect(identity?.textContent).toContain('身份与角色')
    } finally {
      unmount()
    }
    const identitySrc = src().slice(src().indexOf('identity-section'), src().indexOf('back-section'))
    expect(identitySrc).not.toMatch(/\.split\(|parts\[\d+\]/)
  })

  it('返回分区交互真消费：返回链接指向通讯录、刷新按钮真调 refetch', async () => {
    H.detail = { name: '甲' }
    const { host, unmount } = await mountView()
    try {
      const back = regions(host).find(([label]) => label === '返回通讯录')?.[1] as HTMLElement
      expect(back.querySelector('a')?.getAttribute('href')).toBe('/org/directory')
      const before = H.refetchCalls
      ;(Array.from(back.querySelectorAll('button')).find((b) => (b.textContent ?? '').includes('刷新')) as HTMLButtonElement).click()
      await nextTick()
      expect(H.refetchCalls).toBe(before + 1)
    } finally {
      unmount()
    }
  })

  it('四态齐备：错误 alert + 重试、加载/空态 status、不造假成功', async () => {
    H.queryReject = '人员详情加载失败'
    let mounted = await mountView()
    try {
      const alert = mounted.host.querySelector('[role="alert"]')
      expect(alert?.textContent).toContain('人员详情加载失败')
      expect(alert?.querySelector('button')).not.toBeNull()
      mounted.host.querySelector('[role="alert"] button')?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await nextTick()
      expect(H.refetchCalls).toBeGreaterThan(0)
    } finally {
      mounted.unmount()
    }

    H.queryReject = ''
    H.loading = true
    mounted = await mountView()
    try {
      expect(mounted.host.querySelector('[role="status"]')?.textContent).toContain('加载中')
    } finally {
      mounted.unmount()
    }

    H.loading = false
    H.detail = {}
    mounted = await mountView()
    try {
      expect(mounted.host.querySelector('[role="status"]')?.textContent).toMatch(/暂无|—/)
      expect(mounted.host.textContent).not.toMatch(/操作成功|保存成功/)
    } finally {
      mounted.unmount()
    }
  })

  it('id 域一致：路由 id 经门面直达（POST /person/detail/p-1）', async () => {
    H.detail = { name: '甲' }
    const { unmount } = await mountView()
    try {
      expect(H.calls).toContainEqual({ verb: 'post', path: '/person/detail/p-1' })
    } finally {
      unmount()
    }
    // 不存在性守卫（保留源码判据）：视图不得绕开门面直连 api 字面量
    expect(src()).not.toMatch(/api\.(get|post|put|delete)\(/)
    const facades = await import(FACADE)
    H.calls = []
    await (facades as any).orgPersonService.getPersonDetail('p-1')
    expect(H.calls).toEqual([{ verb: 'post', path: '/person/detail/p-1' }])
  })

  it('main.ts person 路由真改 component，通讯录/别名/兜底零回归（保留源码判据：main.ts 有启动副作用不可 import）', () => {
    expect(MAIN_TS).toMatch(/path: '\/org\/person\/:id',\s*name: 'PersonDetailView',\s*component: \(\) => import\('\.\/views\/PersonDetailView\.vue'\),\s*meta: \{ title: '人员详情' \}/)
    expect(MAIN_TS).not.toMatch(/path: '\/org\/person\/:id',\s*redirect:/)
    expect(MAIN_TS).toMatch(/path: '\/org\/directory',\s*name: 'OrgDirectoryView',\s*component: \(\) => import\('\.\/views\/OrgDirectoryView\.vue'\)/)
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '旧 58 别名已整体删除').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
  })
})
