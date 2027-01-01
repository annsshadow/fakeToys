// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
/**
 * runInSandbox 单测：stub 掉 document/window，验证
 *   - 代码经 iframe contentWindow.postMessage 下发（__oa4rust_sandbox_code）
 *   - 结果消息必须来自沙盒 iframe 且带 __oa4rust_sandbox_result 标记（防伪造）
 *   - 超时兜底返回 ok:false
 *   - destroySandbox 解除 window message 监听
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

interface FakeElement {
  tagName: string
  attributes: Record<string, string>
  style: Record<string, string>
  children: unknown[]
  src: string
  srcdoc: string
  contentWindow?: { postMessage: ReturnType<typeof vi.fn> }
  setAttribute: (k: string, v: string) => void
  getAttribute: (k: string) => string | null
  appendChild: (c: unknown) => unknown
  remove: () => void
  addEventListener: (t: string, fn: (e: unknown) => void) => void
  removeEventListener: (t: string, fn: (e: unknown) => void) => void
  __fire: (t: string, e?: unknown) => void
}

function makeElement(tag: string): FakeElement {
  const listeners: Record<string, Array<(e: unknown) => void>> = {}
  const el: FakeElement = {
    tagName: tag,
    attributes: {},
    style: {},
    children: [],
    src: '',
    srcdoc: '',
    setAttribute: (k, v) => (el.attributes[k] = v),
    getAttribute: (k) => el.attributes[k] ?? null,
    appendChild: (c) => {
      el.children.push(c)
      return c
    },
    remove: () => {},
    addEventListener: (t, fn) => {
      if (!listeners[t]) listeners[t] = []
      listeners[t].push(fn)
    },
    removeEventListener: (t, fn) => {
      listeners[t] = (listeners[t] ?? []).filter((f) => f !== fn)
    },
    __fire: (t, e) => {
      for (const fn of listeners[t] ?? []) fn(e)
    },
  }
  return el
}

async function loadSandbox() {
  const iframe: FakeElement & { contentWindow: { postMessage: ReturnType<typeof vi.fn> } } = {
    ...makeElement('iframe'),
    contentWindow: { postMessage: vi.fn() },
  }
  const messageListeners: Array<(e: unknown) => void> = []
  const bodyEl = makeElement('body')
  const created = new Map<string, FakeElement>()
  vi.stubGlobal('document', {
    createElement: (tag: string) => {
      if (tag === 'iframe') return iframe
      return created.get(tag) ?? makeElement(tag)
    },
    body: bodyEl,
    head: makeElement('head'),
  })
  vi.stubGlobal('window', {
    addEventListener: (t: string, fn: (e: unknown) => void) => {
      if (t === 'message') messageListeners.push(fn)
    },
    removeEventListener: (_t: string, fn: (e: unknown) => void) => {
      const i = messageListeners.indexOf(fn)
      if (i >= 0) messageListeners.splice(i, 1)
    },
    location: { origin: 'https://oa.example' },
  })
  const mod = await import('./sandbox')
  return { mod, iframe, body: bodyEl, messageListeners }
}

describe('runInSandbox', () => {
  let sandbox: Awaited<ReturnType<typeof loadSandbox>>

  beforeEach(async () => {
    sandbox = await loadSandbox()
    // 每个用例从干净的 iframe 状态出发（模块级 iframe 单例）。
    sandbox.mod.destroySandbox()
  })

  afterEach(() => {
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
    // sandbox.ts 有模块级 iframe 单例；重置模块图保证每个用例拿到干净状态。
    vi.resetModules()
  })

  it('posts the code into the sandbox iframe and resolves the posted result', async () => {
    const p = sandbox.mod.runInSandbox('console.log(1)')
    // 修复前：iframe 停在 about:blank、代码消息发往 window.location.origin（对
    // opaque-origin 沙盒必 SecurityError）。修复后：src 指向 bootstrap 页，且代码
    // 仅在 iframe load 之后以 targetOrigin '*' 下发。
    expect(sandbox.iframe.src).toMatch(/sandbox\.html$/)
    expect(sandbox.iframe.contentWindow!.postMessage).not.toHaveBeenCalled()
    sandbox.iframe.__fire('load') // 模拟 bootstrap 页加载完成 → 触发下发
    expect(sandbox.iframe.contentWindow!.postMessage).toHaveBeenCalledWith(
      { __oa4rust_sandbox_code: 'console.log(1)', __oa4rust_sandbox_run_id: 1 },
      '*',
    )
    // 模拟沙盒回传结果（source 必须是沙盒 iframe，且带回下发时的 run id）。
    const fire = () =>
      sandbox.messageListeners.forEach((fn) =>
        fn({
          source: sandbox.iframe.contentWindow,
          data: {
            __oa4rust_sandbox_result: true,
            __oa4rust_sandbox_run_id: 1,
            ok: true,
            output: 'done',
            executionTimeMs: 7,
          },
        }),
      )
    fire()
    await expect(p).resolves.toEqual({ ok: true, output: 'done', error: undefined, executionTimeMs: 7 })
  })

  it('ignores result messages from foreign sources (防其它 window 伪造结果)', async () => {
    const p = sandbox.mod.runInSandbox('x')
    const fireForeign = (data: unknown) => sandbox.messageListeners.forEach((fn) => fn({ source: {}, data }))
    fireForeign({ __oa4rust_sandbox_result: true, ok: true, output: 'forged' })
    // 伪造消息不得提前 resolve；真正的结果才生效。
    let resolved = false
    p.then(() => (resolved = true))
    await new Promise((r) => setTimeout(r, 0))
    expect(resolved).toBe(false)
    const runId = 1 // iframe 尚未 load，但 runInSandbox 已分配首个 run id
    sandbox.messageListeners.forEach((fn) =>
      fn({
        source: sandbox.iframe.contentWindow,
        data: { __oa4rust_sandbox_result: true, __oa4rust_sandbox_run_id: runId, ok: true, output: 'real', executionTimeMs: 1 },
      }),
    )
    await expect(p).resolves.toMatchObject({ ok: true, output: 'real' })
  })

  it('ignores messages without the sandbox result marker', async () => {
    const p = sandbox.mod.runInSandbox('x')
    sandbox.messageListeners.forEach((fn) => fn({ source: sandbox.iframe.contentWindow, data: { unrelated: true } }))
    let resolved = false
    p.then(() => (resolved = true))
    await new Promise((r) => setTimeout(r, 0))
    expect(resolved).toBe(false)
  })

  it('force-resolves with ok:false when no result arrives within timeoutMs', async () => {
    const p = sandbox.mod.runInSandbox('hang()', 40)
    const result = await p
    expect(result.ok).toBe(false)
    expect(result.error).toBe('sandbox timed out after 40ms')
    expect(result.executionTimeMs).toBe(40)
  })

  it('the sandbox iframe is created with sandbox="allow-scripts" and no same-origin access', async () => {
    sandbox.mod.runInSandbox('x') // 触发 getOrCreateFrame
    expect(sandbox.iframe.attributes.sandbox).toBe('allow-scripts')
    expect(sandbox.body.children.length).toBeGreaterThan(0) // 已挂到 body
  })

  it('bootstrapSandboxFrame writes srcdoc into the existing frame', () => {
    sandbox.mod.runInSandbox('x') // 先确保 iframe 已创建（bootstrap 对未创建的 frame 是 no-op）
    sandbox.mod.bootstrapSandboxFrame('<script>boot()</script>')
    expect(sandbox.iframe.srcdoc).toBe('<script>boot()</script>')
  })

  it('并发执行时每个调用只消费自己的结果，且不会因共享回调槽而永久挂起', async () => {
    // 真实场景：ProcessDesigner 连续触发两次「运行脚本」。沙箱是单例 iframe，
    // 两段代码会先后被沙箱执行并回传两条结果；调用方必须各拿各的。
    const first = sandbox.mod.runInSandbox('first()', 40)
    const second = sandbox.mod.runInSandbox('second()', 40)
    sandbox.iframe.__fire('load')
    expect(sandbox.iframe.contentWindow!.postMessage).toHaveBeenCalledTimes(2)

    const deliver = (callNo: number, output: string) =>
      sandbox.messageListeners.forEach((fn) =>
        fn({
          source: sandbox.iframe.contentWindow,
          data: {
            __oa4rust_sandbox_result: true,
            __oa4rust_sandbox_run_id: sandbox.iframe.contentWindow!.postMessage.mock.calls[callNo][0]
              .__oa4rust_sandbox_run_id,
            ok: true,
            output,
            executionTimeMs: 1,
          },
        }),
      )
    deliver(0, 'result-of-first')
    deliver(1, 'result-of-second')

    // 软超时：缺陷版本会让首个 promise 永久挂起，不能让它拖垮整个测试套件。
    type Settled = { settled: true; value: unknown } | { settled: false }
    const settle = (promise: Promise<unknown>): Promise<Settled> =>
      Promise.race([
        promise.then((value): Settled => ({ settled: true, value })),
        new Promise<Settled>((resolve) => setTimeout(() => resolve({ settled: false }), 120)),
      ])
    const [a, b] = await Promise.all([settle(first), settle(second)])
    expect(a.settled, '第一个调用不得永久挂起').toBe(true)
    expect(b.settled, '第二个调用不得永久挂起').toBe(true)
    if (a.settled) expect(a.value).toMatchObject({ ok: true, output: 'result-of-first' })
    if (b.settled) expect(b.value).toMatchObject({ ok: true, output: 'result-of-second' })
  })

  it('sandbox.html 回传结果时携带下发消息的 run id', () => {
    const html = readFileSync(resolve(import.meta.dirname, '../../public/sandbox.html'), 'utf-8')
    expect(html).toContain('var runId = e.data.__oa4rust_sandbox_run_id;')
    expect(html).toContain('__oa4rust_sandbox_run_id: runId,')
  })

  it('destroySandbox unregisters the window message listener', () => {
    sandbox.mod.runInSandbox('x')
    expect(sandbox.messageListeners.length).toBe(1)
    sandbox.mod.destroySandbox()
    expect(sandbox.messageListeners.length).toBe(0)
  })

  it('#498 首个超时后的迟到结果不得被第二次调用消费（消息须按 run id 匹配）', async () => {
    const first = sandbox.mod.runInSandbox('slow()', 30)
    sandbox.iframe.__fire('load')
    const firstResult = await first
    expect(firstResult.ok).toBe(false)
    expect(firstResult.error).toBe('sandbox timed out after 30ms')

    const second = sandbox.mod.runInSandbox('fast()', 200)
    expect(sandbox.iframe.contentWindow!.postMessage).toHaveBeenCalledTimes(2)
    const secondPost = sandbox.iframe.contentWindow!.postMessage.mock.calls[1][0]
    expect(secondPost.__oa4rust_sandbox_run_id, '下发的执行消息必须带唯一 run id').toBeTruthy()

    // 模拟第一次执行的迟到结果（旧 sandbox.html 不带 id；修复后 id 不匹配必须丢弃）
    sandbox.messageListeners.forEach((fn) =>
      fn({
        source: sandbox.iframe.contentWindow,
        data: { __oa4rust_sandbox_result: true, ok: true, output: 'late-slow-result', executionTimeMs: 1 },
      }),
    )
    let secondSettled = false
    second.then(() => (secondSettled = true))
    await new Promise((r) => setTimeout(r, 10))
    expect(secondSettled, '超时调用的迟到结果不得串台给后续调用').toBe(false)

    // 第二次执行带正确 id 的结果才被消费
    sandbox.messageListeners.forEach((fn) =>
      fn({
        source: sandbox.iframe.contentWindow,
        data: {
          __oa4rust_sandbox_result: true,
          __oa4rust_sandbox_run_id: secondPost.__oa4rust_sandbox_run_id,
          ok: true,
          output: 'fast-result',
          executionTimeMs: 2,
        },
      }),
    )
    await expect(second).resolves.toMatchObject({ ok: true, output: 'fast-result' })
  })
})
