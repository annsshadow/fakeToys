// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R226 列表加载失败状态消息契约测试（WCAG 4.1.3 Status Messages AA、3.3.1 Error Identification）。
 *
 * ListLoadError.vue 是桌面端 40+ CRUD 视图共用的加载失败组件（全仓 224 处使用）。
 *
 * t744：原文件是「源码文本 + fixture 自证」：
 *  - ①② 从 ListLoadError.vue 源码里截标签，断言 `role="alert"` / `aria-live="assertive"`；
 *  - ③ 的 renderBranch() 更糟：它按源码标签里有没有 role 来**自己拼一个 DOM**，再断言
 *    自己拼出来的 DOM 有 role —— 断言的是自己的实现，不是真实组件。
 * 现改为真挂载 ListLoadError（只依赖 vue），断言真实渲染出的 DOM 语义、文案与重试事件。
 */
import { createApp, h, nextTick } from 'vue'
import { describe, expect, it, vi } from 'vitest'

import ListLoadError from './ListLoadError.vue'

async function mount(mode: 'empty' | 'banner', message = '加载失败，请稍后重试') {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const onRetry = vi.fn()
  const app = createApp({ render: () => h(ListLoadError, { mode, message, onRetry }) })
  app.mount(host)
  await nextTick()
  return { host, app, onRetry }
}

describe('ListLoadError 加载失败状态消息（真挂载，R226 / WCAG 4.1.3、3.3.1）', () => {
  for (const mode of ['empty', 'banner'] as const) {
    it(`${mode} 分支：role=alert + aria-live=assertive + 文案完整 + 重试可触发`, async () => {
      const { host, app, onRetry } = await mount(mode)
      const root = host.querySelector(
        mode === 'empty' ? '.list-error-empty' : '.list-error-banner',
      )
      expect(root, '根元素未渲染').not.toBeNull()
      expect(root?.getAttribute('role')).toBe('alert')
      expect(root?.getAttribute('aria-live')).toBe('assertive')
      expect(root?.querySelector('.list-error-text')?.textContent).toBe('加载失败，请稍后重试')
      const retry = root?.querySelector('.list-error-retry') as HTMLButtonElement
      expect(retry.textContent).toBe('重试')
      retry.click()
      expect(onRetry).toHaveBeenCalledTimes(1)
      app.unmount()
      host.remove()
    })
  }
})
