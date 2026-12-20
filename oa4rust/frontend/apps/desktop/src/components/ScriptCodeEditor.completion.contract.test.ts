// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R605b ScriptCodeEditor 的 xscriptCompletion 补全源（t710）。
 *
 * 旧判据从 SFC 文本里切出 `XSCRIPT_COMPLETIONS` 数组与 `xscriptCompletion` 函数体再
 * `Function(...)` 执行 —— 它确实执行了真实代码，但**依赖源码形状**（切片锚点是
 * `\n]`、函数结束是 `\n}`）：一次缩进/换行调整就能把切片变成空串。
 *
 * 现在改为真挂载 ScriptCodeEditor，并只在**重型依赖的模块边界**上替身
 * （codemirror / @codemirror/*，任务允许），不替身被测组件：
 * `autocompletion({ override: [...] })` 的替身把组件自己注册的补全源截下来，
 * 用例再拿真实上下文去调用它。原「source exposes …」是 fixture 自证，删；
 * 原「with no match returns null」保留为行为（现在直接调真实函数）。
 */
import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  override: null as null | ((context: unknown) => unknown),
}))

vi.mock('@codemirror/autocomplete', () => ({
  autocompletion: (opts: { override: Array<(context: unknown) => unknown> }) => {
    H.override = opts.override[0]
    return { completion: true }
  },
  completionKeymap: [],
}))

vi.mock('@codemirror/commands', () => ({ defaultKeymap: [] }))

vi.mock('@codemirror/state', () => ({
  EditorState: {
    create: () => ({ doc: { toString: () => '' } }),
    readOnly: { of: () => ({ readonly: true }) },
  },
}))

vi.mock('@codemirror/view', () => ({
  keymap: { of: () => ({ keymap: true }) },
}))

vi.mock('codemirror', () => {
  class FakeEditorView {
    static lineWrapping = { lineWrapping: true }
    static editable = { of: () => ({ editable: true }) }
    static updateListener = { of: (fn: unknown) => ({ updateListener: fn }) }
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

const EXPECTED_LABELS = [
  'this',
  'workContext',
  'effectivePerson',
  'organization',
  'resources',
  'applications',
  'console',
  'JSON',
  'Promise',
  'include',
  'print',
  'getValue',
  'setValue',
  'require',
]

interface CompletionResult {
  from: number
  options: Array<{ label: string }>
  validFor: RegExp
}

async function settle(rounds = 30): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

/** 挂载真实组件；返回它自己注册给 CodeMirror 的补全源 */
async function mountAndCapture(): Promise<{
  complete: (context: unknown) => unknown
  unmount: () => void
}> {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp((await import('./ScriptCodeEditor.vue')).default, { modelValue: 'wo' })
  app.mount(host)
  await settle()
  if (!H.override) throw new Error('组件没有把补全源注册进 autocompletion')
  return { complete: H.override, unmount: () => { app.unmount(); host.remove() } }
}

describe('R605b ScriptCodeEditor 补全源（挂载后调用真实函数）', () => {
  it('有匹配时返回 from / 14 个选项 / validFor，且选项顺序固定', async () => {
    const { complete, unmount } = await mountAndCapture()
    try {
      const result = complete({ matchBefore: () => ({ from: 3, text: 'wo' }) }) as CompletionResult
      expect(result).not.toBeNull()
      expect(result.from).toBe(3)
      expect(result.options.map((option) => option.label)).toEqual(EXPECTED_LABELS)
      expect(result.validFor).toBeInstanceOf(RegExp)
      expect(result.validFor.test('workContext')).toBe(true)
      expect(result.validFor.test('a-b')).toBe(false)
    } finally {
      unmount()
    }
  })

  it('无匹配时返回 null（不抛 ReferenceError）', async () => {
    const { complete, unmount } = await mountAndCapture()
    try {
      expect(complete({ matchBefore: () => null })).toBeNull()
    } finally {
      unmount()
    }
  })
})
