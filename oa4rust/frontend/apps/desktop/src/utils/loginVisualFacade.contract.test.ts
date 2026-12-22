// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 登录页视觉门面契约（t9 F4）：登录页是产品门面，回退到 emoji / 霓虹青 /
 * 蓝青撞色渐变 / 营销统计文案属于视觉事故。
 *
 * t675：延续 note 085 判据。能行为化的（emoji、旧营销文案、品牌要素）改为挂载
 * LoginScreen 后断言渲染结果；CSS 颜色/渐变在 jsdom 不可观测（SFC <style> 不注入，
 * getComputedStyle 拿不到），移动端 login.vue 是 uni-app 页面无法在桌面 vitest 挂载，
 * 这两类保留源码断言并已做空白归一化，使格式化不再造成假红。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

vi.mock('@oa4rust/sdk', () => ({
  resolveLandingPath: (p: string) => p,
  resolveSafeRedirect: (q: unknown) => q,
}))
vi.mock('@oa4rust/sdk/vue', () => ({ useSession: () => ({ login: vi.fn() }) }))
vi.mock('vue-router', () => ({
  useRouter: () => ({ replace: vi.fn(), resolve: () => ({ name: 'Login' }) }),
  useRoute: () => ({ query: {} }),
}))

const here = path.dirname(fileURLToPath(import.meta.url))
const frontendRoot = path.resolve(here, '../../../..')
const repoRoot = path.resolve(frontendRoot, '..')
const pcLogin = readFileSync(
  path.join(frontendRoot, 'packages/ui/src/components/LoginScreen.vue'),
  'utf8',
)
const mobileLogin = readFileSync(
  path.join(repoRoot, 'mobile/src/pages/login/login.vue'),
  'utf8',
)
const mobileApp = readFileSync(path.join(repoRoot, 'mobile/src/App.vue'), 'utf8')

/** 源码文本断言不依赖空白/换行：比较前统一折叠。 */
const norm = (s: string): string => s.replace(/\s+/g, ' ').trim()
const escapeRe = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

function cssVar(source: string, name: string): string {
  const match = source.match(new RegExp(`${name}\\s*:\\s*([^;]+);`))
  if (!match) throw new Error(`CSS 变量 ${name} 未定义`)
  return match[1].trim()
}

function ruleBlock(source: string, selector: string): string {
  const start = source.search(new RegExp(escapeRe(selector) + '\\s*\\{'))
  if (start < 0) throw new Error(`缺少规则 ${selector}`)
  return source.slice(start, source.indexOf('}', start))
}

/** 挂载真实 LoginScreen，返回渲染后的 DOM（视觉门面里可在 DOM 上验证的那部分）。 */
async function renderLogin(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: LoginScreen } = await import('../../../../packages/ui/src/components/LoginScreen.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(LoginScreen)
  app.mount(host)
  await nextTick()
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

describe('登录页视觉门面契约', () => {
  // 行为断言（原：源码 not.toMatch(/\p{Extended_Pictographic}/u)）。
  it('PC 登录页渲染结果不含 emoji 字符（回退为 emoji 图标即失败）', async () => {
    const { host, unmount } = await renderLogin()
    expect(host.textContent ?? '', 'LoginScreen 渲染出 emoji').not.toMatch(/\p{Extended_Pictographic}/u)
    unmount()
  })

  // 保留源码断言的理由：颜色是 CSS 属性，jsdom 不注入 SFC <style>，行为层看不到。
  it('PC 登录页不含霓虹青 #00d4ff（回退霓虹撞色即失败）', () => {
    expect(norm(pcLogin).toLowerCase(), '出现霓虹青十六进制').not.toContain('#00d4ff')
    expect(norm(pcLogin), '出现霓虹青 rgb').not.toMatch(/rgba?\(\s*0\s*,\s*212\s*,\s*255/)
  })

  // 行为断言（原：源码 not.toContain 旧文案）。
  it('PC 登录页渲染结果不含旧营销统计文案（回退营销门面即失败）', async () => {
    const { host, unmount } = await renderLogin()
    const text = host.textContent ?? ''
    for (const legacy of ['3000+', '40+', '98%', 'API 接口', '业务模块', '旧系统兼容']) {
      expect(text, `回退旧文案：${legacy}`).not.toContain(legacy)
    }
    unmount()
  })

  // 行为断言（原：源码 toMatch(/<svg/) + 三个标签 toContain）。
  it('PC 登录页保留极简品牌门面要素（内联 SVG + 品牌能力标签）', async () => {
    const { host, unmount } = await renderLogin()
    expect(host.querySelectorAll('svg').length, '缺少内联 SVG 图标').toBeGreaterThan(0)
    for (const tag of ['统一身份', '流程协同', '数据洞察']) {
      expect(host.textContent, `缺少品牌能力标签 ${tag}`).toContain(tag)
    }
    unmount()
  })

  // 保留源码断言的理由：按钮背景色是 CSS 属性，行为层不可观测（同上）。
  it('PC 登录按钮为单一主色实色（回退撞色渐变即失败）', () => {
    const rule = ruleBlock(pcLogin, '.login-btn')
    expect(rule).toMatch(/background:\s*var\(--color-primary\)/)
    expect(rule, '登录按钮出现渐变').not.toMatch(/gradient/i)
  })

  // 保留源码断言的理由：mobile 是 uni-app 页面（uni 运行时 + 自定义元素），桌面 vitest 无法挂载。
  it('移动登录页不含霓虹青与撞色渐变（回退即失败）', () => {
    expect(norm(mobileLogin).toLowerCase(), '出现霓虹青十六进制').not.toContain('#00d4ff')
    expect(norm(mobileLogin), '出现 linear-gradient').not.toMatch(/linear-gradient/i)
    expect(norm(mobileLogin), '出现霓虹青 rgb').not.toMatch(/rgba?\(\s*0\s*,\s*212\s*,\s*255/)
  })

  // 保留源码断言的理由：同上（uni-app 页面，行为层不可挂载）。
  it('移动登录按钮为单一主色实色（回退撞色渐变即失败）', () => {
    const rule = ruleBlock(mobileLogin, '.submit')
    expect(rule).toMatch(/background:\s*var\(--color-primary\)/)
    expect(rule, '登录按钮出现渐变').not.toMatch(/gradient/i)
  })

  // 保留源码断言的理由：--ai-gradient-brand 是 App.vue 的全局 CSS 变量，行为层取不到计算值。
  it('移动品牌渐变 --ai-gradient-brand 不含青色（回退青紫撞色即失败）', () => {
    const brand = cssVar(mobileApp, '--ai-gradient-brand')
    expect(brand).toMatch(/linear-gradient/)
    expect(brand.toLowerCase(), '品牌渐变出现霓虹青').not.toContain('#00d4ff')
    expect(brand, '品牌渐变引用了 --ai-cyan').not.toContain('var(--ai-cyan)')
    expect(brand, '品牌渐变出现霓虹青 rgb').not.toMatch(/rgba?\(\s*0\s*,\s*212\s*,\s*255/)
    const stops = brand.match(/#[0-9a-fA-F]{6}/g) ?? []
    expect(stops.length, '品牌渐变应有至少两个十六进制色标').toBeGreaterThanOrEqual(2)
    for (const stop of stops) {
      const r = Number.parseInt(stop.slice(1, 3), 16)
      const g = Number.parseInt(stop.slice(3, 5), 16)
      const b = Number.parseInt(stop.slice(5, 7), 16)
      expect(b, `${stop} 蓝色通道应为最强（靛蓝同色系）`).toBeGreaterThan(r)
      expect(b, `${stop} 蓝色通道应为最强（靛蓝同色系）`).toBeGreaterThan(g)
    }
  })
})
