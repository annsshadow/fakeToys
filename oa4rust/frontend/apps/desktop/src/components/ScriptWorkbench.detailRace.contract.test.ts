// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 脚本工作台详情回填竞态守卫（R274）—— t714 改为挂载行为断言。
 *
 * 旧判据读 `ScriptWorkbench.vue` 源码切片（openSrc/createSrc/removeSrc）并断言
 * `detailSeq` 的出现位置。现在真挂载 ScriptWorkbench，用 adapter 替身编排「连点两个脚本、
 * 响应乱序返回」，断言 DOM 里的表单与版本历史只认最新那一次。
 *
 * 重型编辑器依赖只在模块边界替身（codemirror / @codemirror/*），不替身被测组件。
 */
import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({ errors: [] as string[] }))

vi.mock('../utils/toast', () => ({
  confirmMsg: vi.fn(async () => true),
  toast: {
    error: (message: string) => {
      H.errors.push(message)
    },
    success: vi.fn(),
    info: vi.fn(),
  },
}))

vi.mock('@codemirror/autocomplete', () => ({
  autocompletion: () => ({}),
  completionKeymap: [],
}))
vi.mock('@codemirror/commands', () => ({ defaultKeymap: [] }))
vi.mock('@codemirror/state', () => ({
  EditorState: {
    create: () => ({ doc: { toString: () => '' } }),
    readOnly: { of: () => ({}) },
  },
}))
vi.mock('@codemirror/view', () => ({ keymap: { of: () => ({}) } }))
vi.mock('codemirror', () => {
  class FakeEditorView {
    static lineWrapping = {}
    static editable = { of: () => ({}) }
    static updateListener = { of: (fn: unknown) => ({ fn }) }
    static theme = (theme: unknown) => ({ theme })
    state: { doc: { toString: () => string } }
    constructor(opts: { state: { doc: { toString: () => string } } }) {
      this.state = opts.state
    }
    dispatch() {}
    destroy() {}
    setState(state: { doc: { toString: () => string } }) {
      this.state = state
    }
  }
  return { basicSetup: [], EditorView: FakeEditorView }
})

interface Deferred<T> {
  promise: Promise<T>
  resolve: (value: T) => void
  reject: (reason?: unknown) => void
}

function deferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void
  let reject!: (reason?: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

async function settle(rounds = 80): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

function makeAdapter() {
  const loads = new Map<string, Deferred<{ name: string; code: string }>>()
  const adapter = {
    list: vi.fn(async () => [
      { id: 'a', name: '脚本 A' },
      { id: 'b', name: '脚本 B' },
    ]),
    load: vi.fn((id: string) => {
      const pending = deferred<{ name: string; code: string }>()
      loads.set(id, pending)
      return pending.promise
    }),
    versions: vi.fn(async (id: string) =>
      id === 'b' ? [{ version: '2', creator: 'bob' }] : [{ version: '1', creator: 'alice' }],
    ),
    create: vi.fn(async () => ({})),
    save: vi.fn(async () => ({})),
    remove: vi.fn(async () => ({})),
  }
  return { adapter, loads }
}

async function mount(adapter: ReturnType<typeof makeAdapter>['adapter']) {
  const { default: ScriptWorkbench } = await import('./ScriptWorkbench.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(ScriptWorkbench, { title: '脚本', adapter })
  app.mount(host)
  await settle()
  return { host, app, unmount: () => { app.unmount(); host.remove() } }
}

const itemButton = (host: HTMLElement, name: string): HTMLButtonElement => {
  const hit = Array.from(host.querySelectorAll('.item')).find((node) =>
    (node.textContent ?? '').includes(name),
  ) as HTMLButtonElement | undefined
  if (!hit) throw new Error('未找到列表项 ' + name)
  return hit
}
const nameInput = (host: HTMLElement): HTMLInputElement =>
  host.querySelector('input[placeholder="脚本名称"]') as HTMLInputElement
const versionText = (host: HTMLElement): string =>
  Array.from(host.querySelectorAll('.version')).map((node) => node.textContent ?? '').join(' | ')

describe('脚本工作台详情回填竞态守卫（R274，挂载行为）', () => {
  it('列表项加载中仍可连点：open 没有在途拦截（否则竞态不可达）', async () => {
    const { adapter, loads } = makeAdapter()
    const { host, unmount } = await mount(adapter)
    try {
      itemButton(host, '脚本 A').click()
      await settle(5)
      expect(itemButton(host, '脚本 A').disabled, '列表项被禁用 ⇒ 竞态不可达').toBe(false)
      itemButton(host, '脚本 B').click()
      await settle(5)
      expect(adapter.load.mock.calls.map((call) => call[0])).toEqual(['a', 'b'])
      // 收尾：把两支挂起的 load 放掉，避免悬挂
      loads.get('a')?.resolve({ name: 'A', code: '' })
      loads.get('b')?.resolve({ name: 'B', code: '' })
      await settle(5)
    } finally {
      unmount()
    }
  })

  it('乱序返回：旧详情不得覆盖新表单与版本历史', async () => {
    const { adapter, loads } = makeAdapter()
    const { host, unmount } = await mount(adapter)
    try {
      itemButton(host, '脚本 A').click()
      await settle(5)
      itemButton(host, '脚本 B').click()
      await settle(5)

      // 后点的 B 先回，先点的 A 后回
      loads.get('b')!.resolve({ name: 'B-new', code: 'b' })
      await settle()
      loads.get('a')!.resolve({ name: 'A-old', code: 'a' })
      await settle()

      expect(nameInput(host).value, '旧详情覆盖了新表单').toBe('B-new')
      expect(versionText(host), '旧详情覆盖了新版本历史').toContain('bob')
      expect(versionText(host), '旧详情覆盖了新版本历史').not.toContain('alice')
    } finally {
      unmount()
    }
  })

  it('新建使在途详情失效：旧脚本不得回填到空白表单', async () => {
    const { adapter, loads } = makeAdapter()
    const { host, unmount } = await mount(adapter)
    try {
      itemButton(host, '脚本 A').click()
      await settle(5)
      ;(host.querySelector('button.link') as HTMLButtonElement).click()
      await settle(5)

      loads.get('a')!.resolve({ name: 'A-old', code: 'a' })
      await settle()

      expect(nameInput(host).value, '新建之后旧详情仍然回填').toBe('')
    } finally {
      unmount()
    }
  })

  it('过期请求的失败不落地：旧 load 的 reject 不得弹错误', async () => {
    const { adapter, loads } = makeAdapter()
    const { host, unmount } = await mount(adapter)
    try {
      H.errors.length = 0
      itemButton(host, '脚本 A').click()
      await settle(5)
      itemButton(host, '脚本 B').click()
      await settle(5)

      loads.get('b')!.resolve({ name: 'B-new', code: 'b' })
      await settle()
      loads.get('a')!.reject(new Error('旧的失败'))
      await settle()

      expect(H.errors, '过期的失败提示落地了').toEqual([])
      expect(nameInput(host).value).toBe('B-new')
    } finally {
      unmount()
    }
  })
})
