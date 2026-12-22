// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R497 发起流程列表：流程名与时间戳去内部键。
 *
 * 旧版本有两类非行为断言，本版按 note 088 分诊收口：
 * - ① 源码文本断言（readFileSync + toContain）：接线三条由 ③ 渲染结果覆盖，
 *   搜索一条改为 ④ 的真挂载交互行为测试；
 * - ④ 内存变异元测试（vi.doMock 把 displayProcessName 换恒等函数）：删除，
 *   改由外部注入反证覆盖（真改 processTitle.ts 后跑本文件，还原 SHA 一致）。
 *
 * 保留的断言全部咬住真实行为：②纯函数契约、③SSR 渲染文本、④真挂载搜索过滤。
 * 格式无关：任何只改源码空白/引号的改动都不影响本文件断言（见 note）。
 */
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { createApp, createSSRApp, h, nextTick } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { createMemoryHistory, createRouter } from 'vue-router'
import { displayProcessName } from '../utils/processTitle'

const VDIR = import.meta.dirname
/** 原始键特征：后端内部前缀或 16 位以上 hex 片段。 */
const RAW_KEY = /s3-process-|work-|start:|[0-9a-f]{16,}/i

const ROWS = [
  { id: 'p1', name: 'S3 流程 s3-process-1795166802579-iom1ys', createTime: '2026-11-20 17:26:42.776359' },
  { id: 'p2', name: '3f2a9c1e-8b7d-4a2e-9f10-2c3d4e5f6a7b', createTime: '2026-11-20 17:26:02.362245' },
  { id: 'p3', name: '报销审批流程', createTime: '2026-11-20 17:25:11' },
]

function makeQueryClient(): QueryClient {
  const queryClient = new QueryClient({ defaultOptions: { queries: { staleTime: 60_000, retry: false } } })
  queryClient.setQueryData(['r44', 'process', 'startable'], { data: ROWS })
  return queryClient
}

async function makeRouter() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:pathMatch(.*)*', component: { render: () => null } }],
  })
  await router.push('/approval/start')
  await router.isReady()
  return router
}

async function loadView() {
  return (await import('./StartProcessView.vue')).default
}

/** ③ 用：SSR 渲染成字符串，检查列表文本。 */
async function renderView(): Promise<string> {
  const View = await loadView()
  const app = createSSRApp({ render: () => h(View) })
  app.use(VueQueryPlugin, { queryClient: makeQueryClient() })
  app.use(await makeRouter())
  return renderToString(app)
}

/** ④ 用：真挂载到 jsdom，返回 host 与卸载函数，可交互输入关键词。 */
async function mountView(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const View = await loadView()
  const app = createApp({ render: () => h(View) })
  app.use(VueQueryPlugin, { queryClient: makeQueryClient() })
  app.use(await makeRouter())
  app.mount(host)
  await nextTick()
  await nextTick()
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

/** 测试辅助：逐字符跳过标签，不用正则做「消毒」；只用于提取 SSR 文本。 */
function stripTags(value: string): string {
  let text = ''
  let inTag = false
  for (const ch of value) {
    if (ch === '<') { inTag = true; continue }
    if (ch === '>') { inTag = false; continue }
    if (!inTag) text += ch
  }
  return text
}

/** 取列表里指定 class 的文本（.process-name / .process-time）。 */
function listText(html: string, cls: string): string[] {
  const re = new RegExp('<span class="' + cls + '"[^>]*>([\\s\\S]*?)<\\/span>', 'g')
  return [...html.matchAll(re)].map((match) => stripTags(match[1]).trim())
}

function inputKeyword(host: HTMLElement, value: string): Promise<void> {
  const input = host.querySelector('#start-process-q') as HTMLInputElement | null
  expect(input, '搜索框 #start-process-q 未渲染').toBeTruthy()
  input!.value = value
  input!.dispatchEvent(new Event('input', { bubbles: true }))
  return nextTick()
}

function renderedNames(host: HTMLElement): string[] {
  return [...host.querySelectorAll('.process-name')].map((n) => (n.textContent ?? '').trim())
}

describe('t50/R497 发起流程列表：流程名与时间戳去内部键（行为级）', () => {
  // ② 纯函数契约：真实调用 displayProcessName，非源码断言，保留。
  //    覆盖原意「复用清洗函数」的函数级边界（可读前缀/纯键回退/可读名原样/空串）。
  it('①displayProcessName：保留可读前缀、纯键回退、可读名原样', () => {
    expect(displayProcessName('S3 流程 s3-process-1795166802579-iom1ys')).toBe('S3 流程')
    expect(displayProcessName('3f2a9c1e-8b7d-4a2e-9f10-2c3d4e5f6a7b')).toBe('未命名流程')
    expect(displayProcessName('报销审批流程')).toBe('报销审批流程')
    expect(displayProcessName('')).toBe('未命名流程')
  })

  // ③ SSR 渲染行为，保留。原 ① 的接线断言「from '../utils/processTitle' /
  //    displayProcessName( / 未直出 {{ p.name }}」均由本用例的渲染结果覆盖：
  //    若视图未复用清洗函数而直出 p.name，下方 names 必含内部键 → 断言红。
  it('②渲染后：流程名不含内部键，时间戳截到分钟不显示微秒', async () => {
    const html = await renderView()
    const names = listText(html, 'process-name')
    const times = listText(html, 'process-time')
    expect(names, '流程名经清洗后应为三条业务名').toEqual(['S3 流程', '未命名流程', '报销审批流程'])
    for (const name of names) expect(name, '流程名仍含内部键：' + name).not.toMatch(RAW_KEY)
    // t143：时间列统一到分钟（formatBusinessDateTime，YYYY-MM-DD HH:mm）。
    expect(times).toEqual(['2026-11-20 17:26', '2026-11-20 17:26', '2026-11-20 17:25'])
    for (const time of times) expect(time, '时间戳仍带微秒：' + time).not.toMatch(/\.\d+/)
    for (const time of times) expect(time, '时间戳仍有秒级三连：' + time).not.toMatch(/\d{2}:\d{2}:\d{2}/)
  })

  // ④ 真挂载交互行为，替代原 ① 第四条源码断言「p.displayName.toLowerCase()
  //    .includes(kw)」与内存变异元测试。关键词 'iom1ys' 只存在于清洗前的原始键，
  //    清洗后显示名为「S3 流程」；若搜索基于原始名，此用例会命中而非空。
  it('③搜索基于清洗后的名称：输入关键词过滤列表，原始键片段搜不到', async () => {
    const { host, unmount } = await mountView()
    try {
      expect(renderedNames(host)).toEqual(['S3 流程', '未命名流程', '报销审批流程'])

      await inputKeyword(host, '报销')
      expect(renderedNames(host)).toEqual(['报销审批流程'])

      await inputKeyword(host, 'S3')
      expect(renderedNames(host)).toEqual(['S3 流程'])

      // 内部键片段只存在于清洗前原始 name；搜它应无匹配，证明搜索用 displayName。
      await inputKeyword(host, 'iom1ys')
      expect(renderedNames(host)).toEqual([])
      expect(host.textContent ?? '').toContain('没有匹配的流程')
    } finally {
      unmount()
    }
  })
})
