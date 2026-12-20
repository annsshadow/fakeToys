// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R567：文件空间「更新时间」展示契约。
 *
 * t776：原来从 ContentFilesView.vue 里正则取 `fileTimeText` 函数体、再用 `new Function`
 * 执行，并用字符串包含判断模板接线。现在改为**真挂载视图**，只断言用户看到的内容：
 *   非空 → 分钟级 YYYY-MM-DD HH:mm；空串 / 纯空白 / 缺字段 → 「—」；uploadTime 回落；
 *   抽屉里的更新时间与表格同源。
 *
 * 原 ⑤⑥⑦ 三条「内存变异元测试」删除：变异由本单的注入反证在视图外完成（见 note），
 * 元测试只是自证 `new Function` 那套机制，不测用户可见行为。
 * 抽屉里 `selectedFile ? … : '—'` 的 null 分支因模板 `v-if="selectedFile"` 在 DOM 不可达，
 * 保留一条源码断言并写明理由。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  files: [] as Array<Record<string, unknown>>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.startsWith('/file/folder/list')) {
        return Promise.resolve({ type: 'success', data: [{ id: '0', name: '根目录' }] })
      }
      if (path.startsWith('/file/assemble/control/file/list')) {
        return Promise.resolve({ type: 'success', data: { data: H.files, total: H.files.length } })
      }
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
  },
  useSession: () => ({ state: { user: null } }),
  extractErrorMessage: (e: unknown) => String((e as Error)?.message ?? e),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      if (opts.enabled && opts.enabled.value === false) return
      isLoading.value = true
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useQueryClient: () => ({ invalidateQueries: async () => {} }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountView() {
  const { default: View } = await import('../views/ContentFilesView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await settle()
  return { host, app }
}

function rows(host: HTMLElement): HTMLElement[] {
  return Array.from(host.querySelectorAll('[data-testid="content-file-row"]')) as HTMLElement[]
}

/** 第 3 列是「更新时间」，只取该单元格，避免同一行其它列的「—」把断言变松。 */
function timeCell(row: HTMLElement): string {
  return (row.querySelectorAll('td')[2]?.textContent ?? '').trim()
}

function drawerTime(drawer: HTMLElement): string {
  const p = Array.from(drawer.querySelectorAll('p')).find((el) => el.textContent?.includes('更新时间：'))
  return (p?.textContent ?? '').trim()
}

async function openPreview(host: HTMLElement, index: number): Promise<HTMLElement> {
  rows(host)[index].dispatchEvent(new MouseEvent('click', { bubbles: true }))
  await settle(20)
  const drawer = host.querySelector('[data-testid="content-file-preview"]') as HTMLElement | null
  expect(drawer, '点行应打开预览抽屉').not.toBeNull()
  return drawer as HTMLElement
}

beforeEach(() => {
  H.files = []
  document.body.innerHTML = ''
})

describe('R567 文件空间更新时间展示', () => {
  it('表格：微秒+时区 → 分钟级；空串/纯空白/缺字段 → 「—」；uploadTime 回落', async () => {
    H.files = [
      { id: 'f1', name: 'a.json', updateTime: '2026-12-10 23:40:52.386302+08' },
      { id: 'f2', name: 'b.json', updateTime: '' },
      { id: 'f3', name: 'c.json', updateTime: '   ' },
      { id: 'f4', name: 'd.json', updateTime: null, uploadTime: '2026-12-02 08:00:00' },
      { id: 'f5', name: 'e.json' },
    ]
    const { host, app } = await mountView()
    try {
      const r = rows(host)
      expect(r).toHaveLength(5)
      expect(timeCell(r[0]), '微秒+时区应收成分钟级').toBe('2026-12-10 23:40')
      expect(timeCell(r[1]), '空串应显示「—」').toBe('—')
      expect(timeCell(r[2]), '纯空白应显示「—」').toBe('—')
      expect(timeCell(r[3]), 'uploadTime 回落').toBe('2026-12-02 08:00')
      expect(timeCell(r[4]), '缺字段应显示「—」').toBe('—')
    } finally {
      app.unmount()
    }
  })

  it('抽屉：更新时间与表格同源格式化；全空显示「—」', async () => {
    H.files = [{ id: 'f1', name: 'a.json', updateTime: '2026-12-10 23:40:52.386302+08' }]
    const first = await mountView()
    try {
      const drawer = await openPreview(first.host, 0)
      expect(drawerTime(drawer)).toBe('更新时间：2026-12-10 23:40')
    } finally {
      first.app.unmount()
    }

    H.files = [{ id: 'f2', name: 'b.json' }]
    const second = await mountView()
    try {
      const drawer = await openPreview(second.host, 0)
      expect(drawerTime(drawer), '全空文件的抽屉也应是「—」').toBe('更新时间：—')
    } finally {
      second.app.unmount()
    }
  })

  it('抽屉 null 兜底（保留：v-if=selectedFile 使该分支在 DOM 不可达，只能锁源码）', () => {
    const src = readFileSync(resolve(import.meta.dirname, 'ContentFilesView.vue'), 'utf8')
    expect(src).toMatch(/selectedFile\s*\?\s*fileTimeText\(selectedFile\)\s*:\s*['"]—['"]/)
  })
})
