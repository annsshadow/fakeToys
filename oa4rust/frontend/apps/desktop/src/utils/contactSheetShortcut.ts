// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t5 UX：多步表单「下一步 / 上一步」键盘化。
 *
 * 真实痛点：长表单在手机上要连续点两次才能切换步骤，键盘用户更是无路可走。
 * 这里把 Ctrl/Cmd+Enter 与 Alt+左/右 汇总到一个可卸载的监听器：调用方只给按钮打
 * data-oa-contact-adv="next|prev"；局部场景再给容器打 data-oa-contact-scope="名字"。
 * - 只拦截明确的组合键，普通 Enter / 左右箭头完全不碰，避免抢输入框换行与光标；
 * - 找不到目标按钮、按钮 disabled/aria-disabled 时静默忽略，绝不误拦浏览器导航；
 * - 触发后同时 click + focus，让键盘焦点跟随步骤走。
 */

type ContactRoot = Document | HTMLElement

function findAction(root: ContactRoot, scope: string | undefined, action: 'next' | 'prev'): HTMLElement | null {
  let searched: ContactRoot | null = root
  if (scope) {
    const scopeSel = `[data-oa-contact-scope="${scope}"]`
    if (typeof (root as Document).querySelector === 'function') {
      searched = (root as Document).querySelector<HTMLElement>(scopeSel) ?? null
    } else if (typeof HTMLElement !== 'undefined' && root instanceof HTMLElement && root.matches(scopeSel)) {
      searched = root
    } else {
      searched = null
    }
  }
  if (!searched || typeof searched.querySelector !== 'function') return null
  const btn = searched.querySelector<HTMLElement>(`[data-oa-contact-adv="${action}"]`)
  if (!btn || btn.hasAttribute('disabled') || btn.getAttribute('aria-disabled') === 'true') return null
  return btn
}

/**
 * @param opts.scope 指定步骤容器 data-oa-contact-scope 值；省略则全局搜索。
 * @returns 卸载函数（幂等）
 */
export function installContactSheetShortcut(root: ContactRoot, opts: { scope?: string } = {}): () => void {
  let disposed = false
  function onKeyDown(e: KeyboardEvent): void {
    if (disposed || e.defaultPrevented) return
    let action: 'next' | 'prev' | null = null
    const plain = !e.altKey && !e.shiftKey
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && plain) action = 'next'
    else if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.key === 'ArrowRight') action = 'next'
    else if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.key === 'ArrowLeft') action = 'prev'
    if (!action) return
    const btn = findAction(root, opts.scope, action)
    if (!btn) return
    e.preventDefault()
    btn.click()
    btn.focus()
  }

  root.addEventListener('keydown', onKeyDown as EventListener)
  return () => {
    if (disposed) return
    disposed = true
    root.removeEventListener('keydown', onKeyDown as EventListener)
  }
}
