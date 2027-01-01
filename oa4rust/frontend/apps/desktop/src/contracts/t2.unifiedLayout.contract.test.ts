// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = dirname(fileURLToPath(import.meta.url))
const repo = resolve(here, '../../../../../../')
function read(rel: string): string {
  return readFileSync(resolve(repo, rel), 'utf8')
}

const desktop = 'oa4rust/frontend/apps/desktop/src/'
const ui = 'oa4rust/frontend/packages/ui/src/components/'

describe('t2 oa4rust desktop + H5 内部布局统一契约', () => {
  it('C9 守卫兼容：.vue 不引入 .pct- 选择器，适配层收敛到 --pct-* 语义令牌', () => {
    const shell = read(`${ui}AppShell.vue`)
    const login = read(`${ui}LoginScreen.vue`)
    for (const [name, text] of [['AppShell.vue', shell], ['LoginScreen.vue', login]] as const) {
      expect(text, name).not.toMatch(/\.pct-[a-z0-9-]+/)
    }
    const shared = read('packages/shared-pc-theme/adapters/oa4rust/theme.css').replace(/\/\*[\s\S]*?\*\//g, '')
    expect(shared.trim()).toMatch(/^:root\[data-pct-theme\][\s\S]*$/)
    expect(shared).not.toMatch(/--(?!pct-)[a-z0-9-]+\s*:/)
    const css = read(`${desktop}styles/o2-design.css`)
      .split('/* t2/t7 本地组件密度与实底安全区')[1]!
      .replace(/\/\*[\s\S]*?\*\//g, '')
    expect(css).not.toMatch(/!important/)
    expect(css).toContain('.pct-ui .pct-card')
    expect(css).toContain('--pct-row-default')
    expect(css).toContain('.pct-error-state')
  })

  it('嵌入态由同源 pctShell 标记 data-pct-embedded，AppShell 保留侧栏/顶栏、仅命令面板去重', () => {
    const adapter = read(`${desktop}adapters/pctShell.ts`)
    expect(adapter).toContain("dataset.pctEmbedded = shellEmbedded ? 'true' : 'false'")
    const shell = read(`${ui}AppShell.vue`)
    expect(shell).toContain("document.documentElement.dataset.pctEmbedded === 'true'")
    expect(shell).toContain("['data-pct-embedded']")
    // t2 恢复：嵌入态侧栏/顶栏/页签保留（inert 与 display:none 已移除），宽度由 --pct-sidebar-w 协调；
    // 仅命令面板（.command-palette/.command-palette-backdrop/.command-scrim）在嵌入态 display:none 去重，
    // Ctrl+K 由主壳统一处理（pctShell 转发 pct:command），openCommandPalette 嵌入态直接 return。
    expect(shell).toMatch(/:root\[data-pct-embedded="true"\][\s\S]*?\.command-palette[\s\S]*?display:\s*none/)
    expect(shell).toMatch(/:root\[data-pct-embedded="true"\][\s\S]*?\.command-palette-backdrop[\s\S]*?display:\s*none/)
    expect(shell).toMatch(/:root\[data-pct-embedded="true"\][\s\S]*?\.command-scrim[\s\S]*?display:\s*none/)
    expect(shell).toContain('if (pctEmbedded.value) return')
    // 侧栏/顶栏/页签不再嵌入态隐藏：嵌入态块内不得再出现 .sidebar/.topbar/.workspace-tabs/.tab-bar display:none
    const embeddedBlock = shell.match(/\/\*[^*]*嵌入统一主壳[\s\S]*?(?=<\/style>)/)?.[0] ?? ''
    expect(embeddedBlock).not.toMatch(/\.sidebar[^{]*display:\s*none/)
    expect(embeddedBlock).not.toMatch(/\.topbar[^{]*display:\s*none/)
    expect(embeddedBlock).not.toMatch(/\.workspace-tabs[^{]*display:\s*none/)
    expect(embeddedBlock).not.toMatch(/\.tab-bar[^{]*display:\s*none/)
    // 命令面板去重 backdrop 仍 inert（仅保留去重）
    expect(shell).toContain(':inert="pctEmbedded ? true : undefined"')
  })

  it('PC 登录卡收敛为 min(420px,100%) / padding32 / 40px 控件密度', () => {
    const login = read(`${ui}LoginScreen.vue`)
    expect(login).toContain('pct-login-card')
    expect(login).toMatch(/\.login-card\s*\{[^}]*width:\s*min\(420px,\s*100%\)/)
    expect(login).toMatch(/\.login-card\s*\{[^}]*padding:\s*32px/)
    expect(login).toMatch(/\.login-card\s*\{[^}]*border-radius:\s*var\(--pct-radius-lg/)
    expect(login).toMatch(/\.form-input\s*\{[^}]*min-height:\s*var\(--pct-control-lg/)
    expect(login).toMatch(/\.login-btn\s*\{[^}]*min-height:\s*var\(--pct-control-lg/)
    expect(login).toMatch(/\.login-btn\s*\{[^}]*background:\s*var\(--color-primary\)/)
    expect(login).toMatch(/\.login-decoration\s*\{[^}]*display:\s*none/)
    const wrapperBlock = login.match(/\.login-wrapper\s*\{([^}]*)\}/)?.[1] ?? ''
    expect(wrapperBlock).not.toMatch(/padding:/)
    const pctUiBlock = read(`${desktop}styles/o2-design.css`).match(/\.pct-ui\s*\{([^}]*)\}/)?.[1] ?? ''
    expect(pctUiBlock).not.toMatch(/--pct-control-lg:/)
  })

  it('未知路径落到统一 404 骨架而非静默跳登录', () => {
    const main = read(`${desktop}main.ts`)
    expect(main).toContain("name: 'NotFound'")
    expect(main).toContain("path: '/:pathMatch(.*)*', redirect: '/login'")
    expect(main).toContain("record.path === '/:pathMatch(.*)*'")
    expect(main).toContain("return { name: 'NotFound'")
    const notFound = read(`${desktop}views/NotFoundView.vue`)
    expect(notFound).toContain('pct-error-state')
    expect(notFound).toContain('role="alert"')
    expect(notFound).toContain('aria-live="assertive"')
    const listError = read(`${desktop}views/ListLoadError.vue`)
    expect(listError).toContain('pct-error-state')
    expect(listError).toContain('role="alert"')
    expect(listError).toMatch(/\.list-error-retry\s*\{[^}]*min-height:\s*var\(--pct-control-lg/)
  })

  it('H5 登录与内容容器收敛到 480px / 44px，嵌入态隐藏返回主壳入口', () => {
    const mobileLogin = read('oa4rust/mobile/src/pages/login/login.vue')
    expect(mobileLogin).toContain('/* #ifdef H5 */')
    expect(mobileLogin).toContain('pct-login-card')
    expect(mobileLogin).toContain('role="alert" aria-live="assertive"')
    expect(mobileLogin).toMatch(/\.login\s*\{\s*max-width:\s*480px/)
    expect(mobileLogin).toMatch(/\.submit\s*\{\s*margin-top:\s*0;\s*min-height:\s*44px/)
    const app = read('oa4rust/mobile/src/App.vue')
    expect(app).toMatch(/\/\* #ifdef H5 \*\/[\s\S]*?\.page\s*\{[^}]*max-width:\s*480px/)
    const bridge = read('oa4rust/mobile/src/theme/pct-bridge.css')
    expect(bridge).toContain('.pct-error-state')
    expect(bridge).toContain(':root[data-pct-embedded="true"] .pct-back-to-shell')
    expect(bridge).not.toMatch(/!important/)
    const h5Adapter = read('oa4rust/mobile/src/adapters/pctShellH5.ts')
    expect(h5Adapter).toContain("root.dataset.pctEmbedded = embedded ? 'true' : 'false'")
  })
})
