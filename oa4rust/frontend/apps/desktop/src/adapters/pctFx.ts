// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * oa4rust 桌面端全构件 GLASS 皮肤薄适配器（统一主壳 t11）。
 *
 * 只做三件事，不触碰业务组件与既有契约：
 * 1. 同步加载按需 FX chunk（fx/pct-fx.css + fx/pct-ui.css）与委托式指针/入场行为；
 * 2. 给 o2-* / ai-* 构件叠加共享 .pct-* 语义皮肤类与满档特效钩子；
 * 3. 组件树变化时增量装饰，卸载时释放观察器与 FX 行为。
 */
import { disposePctFx, loadPctFx } from '@shared-pc/theme/fx/loader.js'

/** 构件 → 共享 .pct-* 语义类（对齐 docs/design/unified-component-skin-spec.md §3） */
const SKIN_MAP: ReadonlyArray<readonly [string, readonly string[]]> = [
  ['.o2-btn', ['pct-btn']],
  ['.o2-btn--primary', ['pct-btn--primary']],
  ['.o2-btn--danger', ['pct-btn--danger']],
  ['.o2-btn--ghost', ['pct-btn--ghost']],
  ['.o2-btn--sm', ['pct-btn--sm']],
  ['.o2-card', ['pct-card', 'pct-reveal', 'pct-spotlight']],
  ['.o2-page-title', ['pct-grad-text']],
  ['.view-header', ['pct-reveal']],
  ['.o2-table', ['pct-table']],
  ['.o2-table-wrap', ['pct-table']],
  ['.o2-table-head', ['pct-table-head']],
  ['.o2-table-row', ['pct-table-row']],
  ['.o2-drawer-panel', ['pct-drawer']],
  ['.o2-searchbar', ['pct-searchbar']],
  ['.o2-searchbar__field', ['pct-input']],
  ['.o2-input', ['pct-input']],
  ['.o2-pill', ['pct-pill']],
  ['.o2-pill--danger', ['pct-pill--danger']],
  ['.o2-pill--success', ['pct-pill--success']],
  ['.o2-list', ['pct-list']],
  ['.o2-list-row', ['pct-list-row']],
  ['.o2-kv', ['pct-kv']],
  ['.o2-avatar', ['pct-avatar']],
  ['.o2-cta', ['pct-btn--soft', 'pct-glow-border']],
  ['.pct-login-title', ['pct-grad-text']],
  ['.pct-login-card', ['pct-reveal']],
  ['.o2-panel-head', ['pct-section-head']],
  ['.o2-tab', ['pct-tab']],
  ['.o2-error-banner', ['pct-alert']],
  ['.o2-empty-guide', ['pct-empty']],
  ['.ai-insight-card', ['pct-card', 'pct-reveal']],
  ['.ai-skeleton-line', ['pct-skeleton']],
]

export function installDesktopPctFx(): () => void {
  const root = document.getElementById('o2-app-root')
  root?.classList.add('pct-ui')
  loadPctFx({ eager: true })

  const decorate = (): void => {
    if (!root) return
    for (const [selector, classes] of SKIN_MAP) {
      root.querySelectorAll(selector).forEach((node) => {
        for (const cls of classes) node.classList.add(cls)
      })
    }
  }

  decorate()
  const observer = new MutationObserver(decorate)
  if (root) observer.observe(root, { childList: true, subtree: true })

  return () => {
    observer.disconnect()
    disposePctFx()
  }
}
