// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * ScriptWorkbench 的删除确认必须走可访问的异步对话框（R199/R274）。
 *
 * t742：旧判据从 `ScriptWorkbench.vue` 的 `<script setup>` 文本里找本地
 * `confirmMsg` 包装器、再 `new Function` 执行它，并断言 import 行里有
 * `from '../utils/toast'`。现在真挂载 ScriptWorkbench，用替身截住
 * `confirmMsg`：
 *
 * - 它返回的是 Promise，且删除**等它 resolve 之后**才发生（async 语义）；
 * - 它 resolve false 时零删除；
 * - 全程不调用原生 `window.confirm`（旧包装器的症状）。
 *
 * 重型编辑器依赖只在模块边界替身（codemirror / @codemirror/*），不替身被测组件。
 */
import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  confirmCalls: [] as string[],
  resolveConfirm: null as null | ((value: boolean) => void),
  removeCalls: [] as string[],
}))

vi.mock('../utils/toast', () => ({
  confirmMsg: (message: string) => {
    H.confirmCalls.push(message)
    return new Promise<boolean>((resolve) => {
      H.resolveConfirm = resolve
    })
  },
  toast: { error: vi.fn(), success: vi.fn(), info: vi.fn() },
}))

vi.mock('@codemirror/autocomplete', () => ({ autocompletion: () => ({}), completionKeymap: [] }))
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

async function settle(rounds = 60): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

const adapter = {
  list: async () => [{ id: 's-1', name: '脚本一' }],
  load: async () => ({ name: '脚本一', code: '' }),
  versions: async () => [],
  create: async () => ({}),
  save: async () => ({}),
  remove: async (id: string) => {
    H.removeCalls.push(id)
  },
}

async function mountWorkbench(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: ScriptWorkbench } = await import('./ScriptWorkbench.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(ScriptWorkbench, { title: '脚本', adapter })
  app.mount(host)
  await settle()
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

const deleteButton = (host: HTMLElement): HTMLButtonElement => {
  const hit = Array.from(host.querySelectorAll('button')).find((node) =>
    (node.textContent ?? '').trim() === '删除',
  ) as HTMLButtonElement | undefined
  if (!hit) throw new Error('找不到删除按钮')
  return hit
}

describe('ScriptWorkbench 删除走可访问异步确认', () => {
  it('确认是异步的：resolve 之前零删除，false 零删除，true 才删；全程不调原生 confirm', async () => {
    const nativeConfirm = vi.spyOn(window, 'confirm').mockImplementation(() => true)
    H.confirmCalls = []
    H.removeCalls = []
    H.resolveConfirm = null
    const { host, unmount } = await mountWorkbench()
    try {
      ;(host.querySelector('.item') as HTMLButtonElement).click()
      await settle()
      deleteButton(host).click()
      await settle(5)

      expect(H.confirmCalls, '删除没有经过 confirmMsg').toHaveLength(1)
      expect(H.confirmCalls[0]).toBeTruthy()
      expect(H.removeCalls, 'confirm 还没 resolve 就删了').toEqual([])

      H.resolveConfirm!(false)
      await settle()
      expect(H.removeCalls, 'confirm=false 仍然删了').toEqual([])

      deleteButton(host).click()
      await settle(5)
      H.resolveConfirm!(true)
      await settle()
      expect(H.removeCalls).toEqual(['s-1'])
      expect(nativeConfirm, '调用了原生 window.confirm').not.toHaveBeenCalled()
    } finally {
      nativeConfirm.mockRestore()
      unmount()
    }
  })
})
