// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * laiyipao-admin 命名统一 + 登录/顶栏可见性契约（用户反馈 m02487 ③）。
 *
 * ①规范命名统一为目录名 laiyipao-admin：品牌名、侧栏/登录标识、顶栏回退标题、
 *   页面标题 BASE_TITLE、index.html 静态标题、package.json 描述、对主壳宣告的
 *   appId 全部一致；旧占位/旧中文产品名不得再出现在用户可见位置。
 * ②独立态：pct-ui 挂在 #app 上（不在 body）；登录卡片/标题/登录按钮结构齐全，
 *   共享 FX 氛围层（.pct-aurora / 粒子 Canvas）z-index:-1 且不接收指针事件，
 *   保证层叠修复后登录按钮可点。
 * ③嵌入态：AdminLayout 的 topbar 保留（含标题/右侧区/登出），不得被嵌入态隐藏。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { PCT_APP_ID } from '../src/theme/pctTheme'

const adminRoot = join(dirname(fileURLToPath(import.meta.url)), '..')
const repoRoot = join(adminRoot, '..', '..')
const read = (p: string) => readFileSync(join(adminRoot, p), 'utf8')
const readRepo = (p: string) => readFileSync(join(repoRoot, p), 'utf8')

// 旧品牌/占位名不得再出现在用户可见源码位置（必要业务文案可保留“管理后台”等中性词）
const OLD_BRAND = /\{\{来一炮\}\}|运营后台|游戏后台/

describe('laiyipao-admin 命名统一', () => {
  it('index.html 静态标题为 laiyipao-admin 且无旧品牌文案', () => {
    const html = read('index.html')
    expect(html).toMatch(/<title>laiyipao-admin<\/title>/)
    expect(html).not.toMatch(OLD_BRAND)
  })

  it('package.json name/description 统一为 laiyipao-admin', () => {
    const pkg = JSON.parse(read('package.json')) as { name: string; description: string }
    expect(pkg.name).toBe('laiyipao-admin')
    expect(pkg.description).toContain('laiyipao-admin')
    expect(pkg.description).not.toMatch(OLD_BRAND)
  })

  it('登录页品牌名与 AdminLayout 品牌名/顶栏回退标题为 laiyipao-admin', () => {
    const login = read('src/views/LoginView.vue')
    expect(login).toContain('<div class="pct-login__name">laiyipao-admin</div>')
    expect(login).not.toMatch(OLD_BRAND)

    const layout = read('src/layouts/AdminLayout.vue')
    expect(layout).toContain('<div class="brand-name">laiyipao-admin</div>')
    expect(layout).toMatch(/route\.meta\.title as string\) \|\| 'laiyipao-admin'/)
    expect(layout).not.toMatch(OLD_BRAND)
  })

  it('路由页面标题 BASE_TITLE 为 laiyipao-admin，标题形如「页面 · laiyipao-admin」', () => {
    const router = read('src/router/index.ts')
    expect(router).toContain("const BASE_TITLE = 'laiyipao-admin'")
    expect(router).toMatch(/document\.title = page \? `\$\{page\} · \$\{BASE_TITLE\}` : BASE_TITLE/)
    expect(router).not.toMatch(OLD_BRAND)
  })

  it('对主壳宣告的 appId 与目录名一致（laiyipao-admin）', () => {
    expect(PCT_APP_ID).toBe('laiyipao-admin')
    const theme = read('src/theme/pctTheme.ts')
    expect(theme).toContain("export const PCT_APP_ID = 'laiyipao-admin'")
  })
})

describe('laiyipao-admin 独立态：pct-ui 在 #app 上、登录卡片与共享 FX 层叠', () => {
  it('#app 是 pct-ui 皮肤作用域，body 不被脚本追加 pct-ui', () => {
    expect(read('index.html')).toMatch(/<div id="app" class="pct-ui"><\/div>/)
    const main = read('src/main.ts')
    expect(main).not.toMatch(/body\.classList\.add\(['"]pct-ui['"]\)/)
    expect(main).toMatch(/loadPctFx\(\)/)
  })

  it('登录卡片/标题/登录按钮结构齐全（可挂载可点击）', () => {
    const login = read('src/views/LoginView.vue')
    expect(login).toContain('class="pct-login"')
    expect(login).toContain('class="pct-login__card"')
    expect(login).toContain('class="pct-login__title"')
    expect(login).toContain('class="pct-login__submit"')
    expect(login).toMatch(/@click="submit"/)
    // 提交走同一 API_BASE 的 adminLogin，不另起硬编码地址
    expect(login).toMatch(/await adminLogin\(/)
  })

  it('共享 FX 氛围层 z-index:-1 且不接收指针事件（登录按钮/顶栏不被 Canvas 遮住）', () => {
    for (const file of ['packages/shared-pc-theme/src/pc-glass.css', 'packages/shared-pc-theme/effects/pc-glass.css']) {
      const css = readRepo(file)
      const aurora = css.match(/\.pct-aurora\{[^}]*\}/)?.[0] ?? ''
      expect(aurora, `${file} .pct-aurora 缺失`).toMatch(/z-index\s*:\s*-1/)
      expect(aurora, `${file} .pct-aurora 须 pointer-events:none`).toMatch(/pointer-events\s*:\s*none/)
      const atmos = css.match(/\.pct-atmos\{[^}]*\}/)?.[0] ?? ''
      expect(atmos, `${file} .pct-atmos 缺失`).toMatch(/z-index\s*:\s*-1/)
      expect(atmos, `${file} .pct-atmos 须 pointer-events:none`).toMatch(/pointer-events\s*:\s*none/)
    }
  })
})

describe('laiyipao-admin 嵌入态：顶栏保留且内容完整', () => {
  it('AdminLayout 保留 el-header.topbar、标题、右侧身份/API/登出三件套', () => {
    const layout = read('src/layouts/AdminLayout.vue')
    expect(layout).toMatch(/<el-header class="topbar">/)
    expect(layout).toContain('<div class="topbar-title">{{ currentTitle }}</div>')
    expect(layout).toContain('class="topbar-right"')
    expect(layout).toContain('class="api-tag"')
    expect(layout).toContain('class="logout-btn"')
  })

  it('嵌入态样式不隐藏 topbar/sidebar（保留子应用业务 chrome）', () => {
    const css = read('src/styles/pct-layout.css')
    expect(css).not.toMatch(/data-pct-embedded[^{]*\{[^}]*(topbar|sidebar)[^}]*display\s*:\s*none/)
    const layout = read('src/layouts/AdminLayout.vue')
    expect(layout).not.toMatch(/data-pct-embedded[\s\S]{0,120}topbar[\s\S]{0,80}display\s*:\s*none/)
  })
})
