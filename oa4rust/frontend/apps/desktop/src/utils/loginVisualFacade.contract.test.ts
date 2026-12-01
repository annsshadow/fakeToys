// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 登录页视觉门面契约（t9 F4）：登录页是产品门面，回退到 emoji / 霓虹青 /
 * 蓝青撞色渐变 / 营销统计文案属于视觉事故。本契约以源码静态断言钉死整改后的
 * 门面形态：否定断言确保"旧门面回来就失败"，肯定断言确保"不能只删不补"。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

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

function cssVar(source: string, name: string): string {
  const match = source.match(new RegExp(`${name}\\s*:\\s*([^;]+);`))
  if (!match) throw new Error(`CSS 变量 ${name} 未定义`)
  return match[1].trim()
}

function ruleBlock(source: string, selector: string): string {
  const start = source.indexOf(`${selector} {`)
  if (start < 0) throw new Error(`缺少规则 ${selector}`)
  return source.slice(start, source.indexOf('}', start))
}

describe('登录页视觉门面契约', () => {
  it('PC 登录页不含 emoji 字符（回退为 emoji 图标即失败）', () => {
    expect(pcLogin, 'LoginScreen.vue 出现 emoji').not.toMatch(
      /\p{Extended_Pictographic}/u,
    )
  })

  it('PC 登录页不含霓虹青 #00d4ff（回退霓虹撞色即失败）', () => {
    expect(pcLogin.toLowerCase(), '出现霓虹青十六进制').not.toContain('#00d4ff')
    expect(pcLogin, '出现霓虹青 rgb').not.toMatch(
      /rgba?\(\s*0\s*,\s*212\s*,\s*255/,
    )
  })

  it('PC 登录页不含旧营销统计文案（回退营销门面即失败）', () => {
    for (const legacy of ['3000+', '40+', '98%', 'API 接口', '业务模块', '旧系统兼容']) {
      expect(pcLogin, `回退旧文案：${legacy}`).not.toContain(legacy)
    }
  })

  it('PC 登录页保留极简品牌门面要素（内联 SVG + 品牌能力标签）', () => {
    expect(pcLogin, '缺少内联 SVG 图标').toMatch(/<svg\b/)
    for (const tag of ['统一身份', '流程协同', '数据洞察']) {
      expect(pcLogin, `缺少品牌能力标签 ${tag}`).toContain(tag)
    }
  })

  it('PC 登录按钮为单一主色实色（回退撞色渐变即失败）', () => {
    const rule = ruleBlock(pcLogin, '.login-btn')
    expect(rule).toMatch(/background:\s*var\(--color-primary\)/)
    expect(rule, '登录按钮出现渐变').not.toMatch(/gradient/i)
  })

  it('移动登录页不含霓虹青与撞色渐变（回退即失败）', () => {
    expect(mobileLogin.toLowerCase(), '出现霓虹青十六进制').not.toContain('#00d4ff')
    expect(mobileLogin, '出现 linear-gradient').not.toMatch(/linear-gradient/i)
    expect(mobileLogin, '出现霓虹青 rgb').not.toMatch(
      /rgba?\(\s*0\s*,\s*212\s*,\s*255/,
    )
  })

  it('移动登录按钮为单一主色实色（回退撞色渐变即失败）', () => {
    const rule = ruleBlock(mobileLogin, '.submit')
    expect(rule).toMatch(/background:\s*var\(--color-primary\)/)
    expect(rule, '登录按钮出现渐变').not.toMatch(/gradient/i)
  })

  it('移动品牌渐变 --ai-gradient-brand 不含青色（回退青紫撞色即失败）', () => {
    const brand = cssVar(mobileApp, '--ai-gradient-brand')
    expect(brand).toMatch(/linear-gradient/)
    expect(brand.toLowerCase(), '品牌渐变出现霓虹青').not.toContain('#00d4ff')
    expect(brand, '品牌渐变引用了 --ai-cyan').not.toContain('var(--ai-cyan)')
    expect(brand, '品牌渐变出现霓虹青 rgb').not.toMatch(
      /rgba?\(\s*0\s*,\s*212\s*,\s*255/,
    )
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
