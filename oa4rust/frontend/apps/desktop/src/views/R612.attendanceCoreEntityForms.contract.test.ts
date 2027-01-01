// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R612：考勤「其他」分组六个核心实体入口由浏览器 prompt 改为中文化内联表单（行为版，t750）。
 *
 * 原文件从 AttendanceApp.vue 截 attCoreEntity 用 new Function 执行，并自带 3 条
 * 变异体反证。本版真挂载 AttendanceApp（mock @oa4rust/sdk 传输层、toast/confirm、
 * localPrompt、@tanstack/vue-query），断言真实 DOM 与真实请求：
 *  - 六个入口打开内联表单，不调用浏览器 prompt；
 *  - 表单 label 全中文；空值 role=alert 拦截且不发请求；
 *  - recordCreate 请求体逐字；
 *  - 删除二次确认，取消不删、确认才发；
 *  - 成功 toast 且刷新明细列表。
 * 原 ⑥⑦⑧ 变异体元测试删除：覆盖者 = 本单外部注入证明（去掉空值拦截 → ② 精确红）。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  posts: [] as Array<{ path: string; body: unknown }>,
  promptCalls: 0,
  confirmResult: true,
  confirmMessages: [] as string[],
  toast: { success: [] as string[], error: [] as string[] },
  listCalls: 0,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.startsWith('/attendance/assemble/control/attendancedetail/filter/list?month=')) {
        H.listCalls++
        return Promise.resolve({ type: 'success', data: [], count: 0 })
      }
      if (path === '/attendance/appeal/list') return Promise.resolve({ data: [] })
      return Promise.resolve({ data: null })
    },
    post: (path: string, body?: unknown) => {
      H.posts.push({ path, body })
      return Promise.resolve({ type: 'success', data: {} })
    },
    put: () => Promise.resolve({}),
    delete: () => Promise.resolve({}),
  },
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { value: { user: { unique: 'u-1' } } } }),
}))

vi.mock('../utils/toast', () => ({
  toast: {
    success: (m: string) => H.toast.success.push(String(m)),
    error: (m: string) => H.toast.error.push(String(m)),
  },
  confirmMsg: (m: string) => {
    H.confirmMessages.push(String(m))
    return Promise.resolve(H.confirmResult)
  },
}))

vi.mock('../utils/localPrompt', async () => {
  const { defineComponent, h } = await import('vue')
  return {
    LocalPromptHost: defineComponent({ name: 'LocalPromptHost', render: () => h('div') }),
    localPrompt: () => {
      H.promptCalls++
      return Promise.resolve('')
    },
  }
})

vi.mock('@tanstack/vue-query', async () => {
  const { ref } = await import('vue')
  const fns = new Map<string, () => Promise<unknown>>()
  const datas = new Map<string, { value: unknown }>()
  const keyOf = (key: unknown[]) =>
    JSON.stringify(key.map((v) => (v && typeof v === 'object' && 'value' in (v as object) ? (v as { value: unknown }).value : v)))
  return {
    useQuery: (opts: { queryKey: unknown[]; queryFn: () => Promise<unknown> }) => {
      const key = keyOf(opts.queryKey)
      const data = ref<unknown>(null)
      fns.set(key, opts.queryFn)
      datas.set(key, data)
      void Promise.resolve().then(async () => {
        data.value = await opts.queryFn()
      })
      return { data, isFetching: ref(false), error: ref(null) }
    },
    useQueryClient: () => ({
      invalidateQueries: async ({ queryKey }: { queryKey: unknown[] }) => {
        const prefix = keyOf(queryKey)
        // TanStack 部分前缀匹配：同一月份下的当前页与整月统计查询一并失效。
        for (const [key, fn] of fns) {
          if (key === prefix || key.startsWith(prefix.slice(0, -1) + ',')) {
            const data = datas.get(key)
            if (data) data.value = await fn()
          }
        }
      },
    }),
    useMutation: () => ({ mutate: () => {}, mutateAsync: async () => {} }),
  }
})

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await nextTick()
    await new Promise((r) => setTimeout(r, 0))
  }
}

async function mountApp(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: AttendanceApp } = await import('./AttendanceApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(AttendanceApp)
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

function buttonWith(scope: ParentNode, text: string): HTMLButtonElement | null {
  return (Array.from(scope.querySelectorAll('button')).find((b) => b.textContent?.includes(text)) as HTMLButtonElement) ?? null
}

async function click(el: Element | null): Promise<void> {
  if (!el) throw new Error('找不到要点击的元素')
  ;(el as HTMLElement).click()
  await flush()
}

function setInput(host: HTMLElement, id: string, value: string): void {
  const el = host.querySelector('#' + id) as HTMLInputElement | null
  if (!el) throw new Error('未找到输入框: ' + id)
  el.value = value
  el.dispatchEvent(new Event('input'))
}

async function submitForm(host: HTMLElement): Promise<void> {
  const form = host.querySelector('[data-testid="attendance-config-form"]') as HTMLFormElement | null
  if (!form) throw new Error('未找到配置表单')
  form.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
  await flush()
}

const entryInputs: Array<[string, string[]]> = [
  ['建考勤记录', ['att-core-user', 'att-core-checkin']],
  ['改考勤记录', ['att-core-record-id']],
  ['删考勤记录', ['att-core-record-id']],
  ['建考勤规则', ['att-core-rule-name', 'att-core-rule-start', 'att-core-rule-end']],
  ['改考勤规则', ['att-core-rule-id']],
  ['删考勤规则', ['att-core-rule-id']],
]

/** 只统计本页核心实体写请求（挂载时还有别的自动请求，如 v2 请假列表）。 */
function corePosts(): Array<{ path: string; body: unknown }> {
  return H.posts.filter((p) => p.path.startsWith('/attendance/core/entity/'))
}

beforeEach(() => {
  H.posts.length = 0
  H.promptCalls = 0
  H.confirmResult = true
  H.confirmMessages.length = 0
  H.toast.success.length = 0
  H.toast.error.length = 0
  H.listCalls = 0
  document.body.innerHTML = ''
})

describe('R612 考勤核心实体六入口内联表单（行为）', () => {
  it('①六个入口打开内联表单，全程不调用浏览器 prompt', async () => {
    const { host, unmount } = await mountApp()
    for (const [text, ids] of entryInputs) {
      await click(buttonWith(host, text))
      expect(host.querySelector('[data-testid="attendance-config-form"]'), text + ' 未打开表单').not.toBeNull()
      for (const id of ids) expect(host.querySelector('#' + id), text + ' 缺输入框 ' + id).not.toBeNull()
      await click(host.querySelector('.cfg-cancel'))
    }
    expect(H.promptCalls, '入口不得调用浏览器 prompt').toBe(0)
    unmount()
  })

  it('②表单 label 全中文，空值 role=alert 拦截且不发请求', async () => {
    const { host, unmount } = await mountApp()
    await click(buttonWith(host, '建考勤记录'))
    const labels = Array.from(host.querySelectorAll('.cfg-field label')).map((l) => l.textContent?.trim())
    expect(labels).toEqual(['人员账号', '打卡时间'])
    await submitForm(host)
    const alert = host.querySelector('[data-testid="attendance-config-error"]')
    expect(alert?.textContent).toContain('请输入人员账号')
    expect(alert?.getAttribute('role')).toBe('alert')
    expect(corePosts()).toHaveLength(0)
    await click(host.querySelector('.cfg-cancel'))

    await click(buttonWith(host, '建考勤规则'))
    expect(Array.from(host.querySelectorAll('.cfg-field label')).map((l) => l.textContent?.trim())).toEqual([
      '规则名称',
      '开始时间',
      '结束时间',
    ])
    setInput(host, 'att-core-rule-name', '夜班规则')
    await submitForm(host)
    expect(host.querySelector('[data-testid="attendance-config-error"]')?.textContent).toContain('请输入开始时间')
    expect(corePosts()).toHaveLength(0)
    unmount()
  })

  it('③recordCreate 请求体含真实人员账号与打卡时间', async () => {
    const { host, unmount } = await mountApp()
    await click(buttonWith(host, '建考勤记录'))
    setInput(host, 'att-core-user', 'U-1')
    setInput(host, 'att-core-checkin', '2026-11-22 09:00')
    await submitForm(host)
    expect(corePosts()).toEqual([
      { path: '/attendance/core/entity/record/create', body: { userId: 'U-1', checkInTime: '2026-11-22 09:00', status: 'normal' } },
    ])
    unmount()
  })

  it('④删除类保留二次确认，取消则不删、确认才发', async () => {
    const { host, unmount } = await mountApp()
    H.confirmResult = false
    await click(buttonWith(host, '删考勤记录'))
    setInput(host, 'att-core-record-id', 'r-1')
    await submitForm(host)
    expect(H.confirmMessages[0]).toContain('确定删除该考勤记录')
    expect(corePosts()).toHaveLength(0)

    H.confirmResult = true
    await submitForm(host)
    expect(corePosts()).toEqual([{ path: '/attendance/core/entity/record/r-1/delete', body: {} }])

    H.confirmResult = false
    await click(buttonWith(host, '删考勤规则'))
    setInput(host, 'att-core-rule-id', 'k-1')
    await submitForm(host)
    expect(H.confirmMessages.some((m) => m.includes('确定删除该考勤规则'))).toBe(true)
    expect(corePosts()).toHaveLength(1)
    unmount()
  })

  it('⑤成功 toast 且刷新明细列表', async () => {
    const { host, unmount } = await mountApp()
    const before = H.listCalls
    await click(buttonWith(host, '建考勤记录'))
    setInput(host, 'att-core-user', 'U-1')
    setInput(host, 'att-core-checkin', '2026-11-22 09:00')
    await submitForm(host)
    expect(H.toast.success).toContain('考勤核心实体操作已提交')
    expect(H.listCalls, '成功后必须刷新明细列表与整月统计').toBe(before + 2)
    unmount()
  })
})
