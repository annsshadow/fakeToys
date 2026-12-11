// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t49 契约：浏览页详情抽屉可收藏。
 * 静态钉端点形状与伪按钮 a11y；运行时经 esbuild + vm 真执行
 * openPendingDetail / collectTitleOf / collectUrlOf / collectCurrent，钉 busy 防重入、
 * created 区分 toast、失败透传后端原因；并用变异体做正向反证（去掉守卫必须变红）。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { collectApi } from '../../services'
import { readableProcessName } from '../../services/processDisplayName'

const here = path.dirname(fileURLToPath(import.meta.url))
const pageSrc = readFileSync(path.join(here, 'browse.vue'), 'utf8')
const servicesSrc = readFileSync(path.join(here, '../../services/index.ts'), 'utf8')
const template = pageSrc.slice(pageSrc.indexOf('<template>'), pageSrc.indexOf('</template>'))
const detail = template.slice(template.indexOf('aria-label="详情"'))

afterEach(() => {
  vi.unstubAllGlobals()
})

function scriptBody(): string {
  const open = pageSrc.indexOf('>', pageSrc.indexOf('<script setup'))
  const close = pageSrc.indexOf('</script>', open)
  return pageSrc.slice(open + 1, close)
}

interface SandboxRefs {
  detail?: unknown
  row?: unknown
  collecting?: boolean
  pendingId?: string
  rows?: unknown[]
  create?: (payload: { title: string; url: string }) => Promise<{ data?: unknown }>
}

async function extracted(refs: SandboxRefs = {}, mutate?: (src: string) => string): Promise<any> {
  const body = scriptBody()
  const start = body.indexOf('async function openPendingDetail')
  const end = body.indexOf('function switchTab', start)
  expect(start).toBeGreaterThan(-1)
  expect(end).toBeGreaterThan(start)
  const raw = body.slice(start, end)
  const snippet = (
    await transformWithEsbuild(mutate ? mutate(raw) : raw, 't49-browse.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  const collecting = { value: refs.collecting === true }
  const opened: unknown[] = []
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    detail: { value: refs.detail ?? null },
    lastDetailRow: { value: refs.row ?? null },
    collecting,
    pendingDetailId: { value: refs.pendingId ?? '' },
    rows: { value: refs.rows ?? [] },
    open: async (row: unknown) => {
      opened.push(row)
    },
    toasts: [] as string[],
    createCalls: [] as Array<{ title: string; url: string }>,
    onLoadCb: null as null | ((options?: Record<string, string>) => void),
  }
  sandbox.uni = {
    showToast: (options: { title: string }) => {
      sandbox.toasts.push(options.title)
    },
  }
  sandbox.collectApi = {
    create: async (payload: { title: string; url: string }) => {
      sandbox.createCalls.push(payload)
      if (refs.create) return refs.create(payload)
      return { data: { created: true } }
    },
  }
  sandbox.readableProcessName = readableProcessName
  // vm 内是另一套内建对象：错误由宿主 Realm 抛出时，instanceof Error 必须用同一 Realm 的构造器。
  sandbox.Error = Error
  sandbox.onLoad = (cb: (options?: Record<string, string>) => void) => {
    sandbox.onLoadCb = cb
  }
  vm.createContext(sandbox)
  new vm.Script(
    snippet + '\nmodule.exports = { openPendingDetail, collectTitleOf, collectUrlOf, collectCurrent }',
  ).runInContext(sandbox)
  return { ...sandbox.module.exports, sandbox, opened, collecting }
}

describe('collectApi.create 端点形状', () => {
  const block = servicesSrc.slice(servicesSrc.indexOf('export const collectApi'), servicesSrc.indexOf('export const contentCenter'))

  it('create 打 POST /program/collect 且 body 为 title/url', () => {
    expect(block).toContain('create: (payload: { title: string; url: string })')
    expect(block).toContain('mapi.post<')
    expect(block).toContain("'/program/collect', payload")
  })

  it('既有 list/remove 路径与签名未改', () => {
    expect(block).toContain("list: () => list(mapi.get<Record<string, unknown>[]>('/program/collect/list'))")
    expect(block).toContain('remove: (id: string) => mapi.delete<never>(')
    expect(block).toContain('/program/collect/delete/')
    expect(block).toContain('{ discardResponse: true }')
  })

  it('真实调用：POST /program/collect，body 携带 title/url，created 透传', async () => {
    const calls: Array<{ method: string; url: string; data?: unknown }> = []
    vi.stubGlobal('uni', {
      request: (options: { method: string; url: string; data?: unknown; success: (r: unknown) => void }) => {
        calls.push({ method: options.method, url: options.url, data: options.data })
        options.success({ statusCode: 200, data: { success: true, data: { id: 'c1', created: true } } })
      },
    })
    const resp = await collectApi.create({ title: '标题', url: '/pages/browse/browse?id=p1' })
    expect(calls[0].method).toBe('POST')
    expect(calls[0].url).toBe('/program/collect')
    expect(calls[0].data).toEqual({ title: '标题', url: '/pages/browse/browse?id=p1' })
    expect(resp.data?.created).toBe(true)
  })
})

describe('详情抽屉收藏伪按钮', () => {
  const buttonLine = detail.split('\n').find((line) => line.includes('class="detail-collect"')) ?? ''

  it('存在且键盘可达、busy 绑定禁用', () => {
    expect(buttonLine).not.toBe('')
    expect(buttonLine).toContain('role="button"')
    expect(buttonLine).toContain('tabindex="0"')
    expect(buttonLine).toContain('aria-label="收藏当前内容"')
    expect(buttonLine).toContain('@tap="collectCurrent"')
    expect(buttonLine).toContain('@keydown.enter="collectCurrent"')
    expect(buttonLine).toContain('@keydown.space.prevent="collectCurrent"')
    expect(buttonLine).toContain(':class="{ disabled: collecting }"')
  })

  it('正向反证：移除收藏动作后判定必须为假', () => {
    const has = (src: string): boolean =>
      src.includes('@tap="collectCurrent"') &&
      src.includes('@keydown.enter="collectCurrent"') &&
      src.includes('role="button"')
    expect(has(detail)).toBe(true)
    expect(has(detail.replace('@tap="collectCurrent"', ''))).toBe(false)
  })
})

describe('collectCurrent 运行时行为', () => {
  it('成功新建：已收藏，且 title/url 来自真实记录', async () => {
    const h = await extracted({ detail: { title: ' OA 门户 ' }, row: { id: 'page-1' } })
    await h.collectCurrent()
    expect(h.sandbox.createCalls).toEqual([{ title: 'OA 门户', url: '/pages/browse/browse?id=page-1' }])
    expect(h.sandbox.toasts).toEqual(['已收藏'])
    expect(h.collecting.value).toBe(false)
  })

  it('后端幂等 created=false：提示已在收藏中', async () => {
    const h = await extracted({
      detail: { title: 'x' },
      row: { id: 'p1' },
      create: async () => ({ data: { created: false } }),
    })
    await h.collectCurrent()
    expect(h.sandbox.toasts).toEqual(['已在收藏中'])
  })

  it('失败：原样展示后端中文原因，绝不显示已收藏', async () => {
    const h = await extracted({
      detail: { title: 'x' },
      row: { id: 'p1' },
      create: async () => {
        throw new Error('标题不能为空')
      },
    })
    await h.collectCurrent()
    expect(h.sandbox.toasts).toEqual(['标题不能为空'])
  })

  it('busy 期间重复触发只发一次请求', async () => {
    let release!: (value: { data?: unknown }) => void
    const gate = new Promise<{ data?: unknown }>((resolveGate) => {
      release = resolveGate
    })
    const h = await extracted({ detail: { title: 'x' }, row: { id: 'p1' }, create: () => gate })
    const first = h.collectCurrent()
    const second = h.collectCurrent()
    expect(h.sandbox.createCalls.length).toBe(1)
    release({ data: { created: true } })
    await Promise.all([first, second])
    expect(h.sandbox.createCalls.length).toBe(1)
    expect(h.collecting.value).toBe(false)
  })

  it('正向反证：去掉 busy 守卫后同一场景会发两次', async () => {
    let release!: (value: { data?: unknown }) => void
    const gate = new Promise<{ data?: unknown }>((resolveGate) => {
      release = resolveGate
    })
    const h = await extracted(
      { detail: { title: 'x' }, row: { id: 'p1' }, create: () => gate },
      (src) => src.replace('if (collecting.value || !detail.value) return', ''),
    )
    const first = h.collectCurrent()
    const second = h.collectCurrent()
    expect(h.sandbox.createCalls.length).toBe(2)
    release({ data: { created: true } })
    await Promise.all([first, second])
  })
})

describe('标题与深链', () => {
  it('内部键不当标题：走 t34 单一清洗口径', async () => {
    const h = await extracted({ detail: { title: 's3-process-1760000000000-abc123' }, row: { id: 'w-1' } })
    expect(h.collectTitleOf()).toBe('未命名流程')
  })

  it('详情无标题时回退列表行名称，url 用真实 id', async () => {
    const h = await extracted({ detail: { foo: 1 }, row: { name: '门户首页', id: 'p1' } })
    expect(h.collectTitleOf()).toBe('门户首页')
    expect(h.collectUrlOf()).toBe('/pages/browse/browse?id=p1')
  })

  it('深链 id 在列表就绪后打开对应行，未知 id 给出可读提示', async () => {
    const row = { id: 'p1' }
    const hit = await extracted({ rows: [row], pendingId: 'p1' })
    await hit.openPendingDetail()
    expect(hit.opened).toEqual([row])
    expect(hit.sandbox.pendingDetailId.value).toBe('')

    const miss = await extracted({ rows: [], pendingId: 'nope' })
    await miss.openPendingDetail()
    expect(miss.sandbox.toasts).toEqual(['未找到该内容'])
  })
})
