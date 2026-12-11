// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t50 渲染级断言：发起流程页不得直出后端内部键与微秒时间戳。
 * 用 SSR（vue/server-renderer）挂载真实视图，门面被替换为桩，预置 vue-query 缓存让列表同步渲染；
 * 断言的是渲染后的列表文本，不是源码字符串。反证用例把 displayProcessName 换回恒等函数，
 * 证明列表断言在未清洗时确实会红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { createSSRApp, h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { createMemoryHistory, createRouter } from 'vue-router'
import { displayProcessName } from '../utils/processTitle'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'StartProcessView.vue')
/** 原始键特征：后端内部前缀或 16 位以上 hex 片段。 */
const RAW_KEY = /s3-process-|work-|start:|[0-9a-f]{16,}/i

const ROWS = [
  { id: 'p1', name: 'S3 流程 s3-process-1795166802579-iom1ys', createTime: '2026-11-20 17:26:42.776359' },
  { id: 'p2', name: '3f2a9c1e-8b7d-4a2e-9f10-2c3d4e5f6a7b', createTime: '2026-11-20 17:26:02.362245' },
  { id: 'p3', name: '报销审批流程', createTime: '2026-11-20 17:25:11' },
]

async function renderView(): Promise<string> {
  const queryClient = new QueryClient({ defaultOptions: { queries: { staleTime: 60_000, retry: false } } })
  queryClient.setQueryData(['r44', 'process', 'startable'], { data: ROWS })
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:pathMatch(.*)*', component: { render: () => null } }],
  })
  await router.push('/approval/start')
  await router.isReady()
  const { default: View } = await import('./StartProcessView.vue')
  const app = createSSRApp({ render: () => h(View) })
  app.use(VueQueryPlugin, { queryClient })
  app.use(router)
  return renderToString(app)
}

/** 取列表里指定 class 的文本（.process-name / .process-time）。 */
function listText(html: string, cls: string): string[] {
  const re = new RegExp('<span class="' + cls + '"[^>]*>([\\s\\S]*?)<\\/span>', 'g')
  return [...html.matchAll(re)].map((match) => match[1].replace(/<[^>]*>/g, '').trim())
}

describe('t50 发起流程列表：流程名与时间戳去内部键（渲染级）', () => {
  it('①视图复用 processTitle 的清洗函数，列表不再裸渲染 p.name', () => {
    const source = readFileSync(VIEW, 'utf8')
    expect(source, '未复用 processTitle').toContain("from '../utils/processTitle'")
    expect(source, '未使用清洗函数').toContain('displayProcessName(')
    expect(source, '列表仍直出原始名').not.toContain('{{ p.name }}')
    expect(source, '搜索必须基于清洗后的名称').toContain('p.displayName.toLowerCase().includes(kw)')
  })

  it('②displayProcessName：保留可读前缀、纯键回退、可读名原样', () => {
    expect(displayProcessName('S3 流程 s3-process-1795166802579-iom1ys')).toBe('S3 流程')
    expect(displayProcessName('3f2a9c1e-8b7d-4a2e-9f10-2c3d4e5f6a7b')).toBe('未命名流程')
    expect(displayProcessName('报销审批流程')).toBe('报销审批流程')
    expect(displayProcessName('')).toBe('未命名流程')
  })

  it('③渲染后：流程名不含内部键，时间戳截到秒不显示微秒', async () => {
    const html = await renderView()
    const names = listText(html, 'process-name')
    const times = listText(html, 'process-time')
    expect(names).toEqual(['S3 流程', '未命名流程', '报销审批流程'])
    for (const name of names) expect(name, '流程名仍含内部键：' + name).not.toMatch(RAW_KEY)
    // t143：时间列统一到分钟（formatBusinessDateTime，YYYY-MM-DD HH:mm），不再截到秒。
    expect(times).toEqual(['2026-11-20 17:26', '2026-11-20 17:26', '2026-11-20 17:25'])
    for (const time of times) expect(time, '时间戳仍带微秒：' + time).not.toMatch(/\.\d+/)
    for (const time of times) expect(time, '时间戳仍有秒级三连：' + time).not.toMatch(/\d{2}:\d{2}:\d{2}/)
  })

  it('④反证：displayProcessName 换成恒等函数后，③的流程名断言必须变红', async () => {
    vi.resetModules()
    vi.doMock('../utils/processTitle', async (importOriginal) => ({
      ...(await importOriginal<typeof import('../utils/processTitle')>()),
      displayProcessName: (name?: string) => String(name ?? ''),
    }))
    try {
      const names = listText(await renderView(), 'process-name')
      expect(names.some((name) => RAW_KEY.test(name)), '恒等函数下内部键必须重新出现，否则③的断言形同虚设').toBe(true)
    } finally {
      vi.doUnmock('../utils/processTitle')
      vi.resetModules()
    }
  })
})
