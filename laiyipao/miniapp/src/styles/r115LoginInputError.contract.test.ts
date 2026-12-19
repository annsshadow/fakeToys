// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R115 登录表单错误态输入框红框契约（test-first RED）。
 * 真实 fs.readFileSync 读 login/verify/signin.vue + tokens.css；唯一锚点 + 块定位，不依赖行号。
 * 缺口：login scoped style 无 .input-error 规则 => 模板死 class，错误态无红框。
 * 不变量：两处模板绑定、R107 语义、verify/signin 范式、令牌 --bad 与三锚点、零 --r115-、.inp 原声明。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const srcRoot = join(__dirname, '..')
const read = (rel: string): string => readFileSync(join(srcRoot, rel), 'utf8')
const BS = String.fromCharCode(92)
const DQ = String.fromCharCode(34)
const SQ = String.fromCharCode(39)
const rx = (parts: string[]): RegExp => new RegExp(parts.join(''), 'i')

const LOGIN = 'pages/login/login.vue'
const VERIFY = 'subPackages/extra/pages/verify/verify.vue'
const SIGNIN = 'subPackages/extra/pages/signin/signin.vue'
const TOKENS = 'styles/tokens.css'

const BIND = ":class=" + DQ + "{ " + SQ + "input-error" + SQ + ": !!errMsg }" + DQ
const ARIA_INVALID = ":aria-invalid=" + DQ + "!!errMsg" + DQ
const ARIA_DESC = ":aria-describedby=" + DQ + SQ + "login-err" + SQ + DQ
const BORDER_BAD = rx(["border-color", BS + "s*", ":", BS + "s*", "var", BS + "(", "--bad", BS + ")", BS + "s*", ";"])

const cache = new Map<string, string>()
const src = (rel: string): string => {
  let s = cache.get(rel)
  if (s === undefined) { s = read(rel); cache.set(rel, s) }
  return s
}

// 取含 v-model="xxx" 的 input 开标签（跨行容错）
function inputBlock(s: string, vmodel: string): string {
  const vm = s.indexOf("v-model=" + DQ + vmodel + DQ)
  if (vm < 0) return ''
  const start = s.lastIndexOf("<input", vm)
  if (start < 0 || vm - start > 400) return ''
  const end = s.indexOf(">", vm)
  return end < 0 ? '' : s.slice(start, end + 1)
}

// 取 <style scoped> 内容（不依赖行号）
function scopedStyle(s: string): string {
  const a = s.indexOf("<style scoped>")
  if (a < 0) return ''
  const open = s.indexOf(">", a)
  if (open < 0) return ''
  const b = s.indexOf("</style>", open)
  return b < 0 ? '' : s.slice(open + 1, b)
}

// 取 scoped style 中直接以 selector + " {" 开始的规则体
function styleRule(s: string, selector: string): string {
  const st = scopedStyle(s)
  const i = st.indexOf(selector + " {")
  if (i < 0) return ''
  const open = st.indexOf("{", i)
  const close = st.indexOf("}", open)
  return open < 0 || close < 0 ? '' : st.slice(open, close + 1)
}

describe('R115 登录错误态输入框红框契约', () => {
  const login = src(LOGIN)
  const st = scopedStyle(login)

  it('缺口 G1：login scoped style 存在 .input-error 规则（当前为零条）', () => {
    expect(st, "login.vue 未找到 <style scoped> 块").not.toBe('')
    expect(styleRule(login, ".input-error"), "scoped style 内无 .input-error 规则，模板 input-error 是死 class").not.toBe('')
  })

  it('缺口 G2：该规则含 border-color: var(--bad)（不是硬编码或别的色）', () => {
    const rule = styleRule(login, ".input-error")
    expect(rule, "无 .input-error 规则可供检查").not.toBe('')
    expect(rule, ".input-error 规则未把边框设为 var(--bad)").toMatch(BORDER_BAD)
  })

  it('缺口 G3：.input-error 规则位于 .inp 规则之后的同一 scoped style 内', () => {
    const inp = st.indexOf(".inp {")
    const err = st.indexOf(".input-error {")
    expect(inp, ".inp 原规则缺失，定位锚点不可解析").toBeGreaterThan(-1)
    expect(err, ".input-error 规则不存在").toBeGreaterThan(-1)
    expect(err, ".input-error 必须写在 .inp 之后（照 verify.vue R83 范式）").toBeGreaterThan(inp)
  })

  it('缺口 G4：错误框颜色走 --bad 令牌而非硬编码 #ff7b72 或其他色值', () => {
    const rule = styleRule(login, ".input-error")
    expect(rule, "无 .input-error 规则可供检查").not.toBe('')
    expect(rule, "不得硬编码色值，须消费 var(--bad)").not.toMatch(/#[0-9a-fA-F]{6}/)
    expect(rule, "错误框不得使用 --accent 等其他令牌").not.toContain("--accent")
  })

  it('不变量 I1：两处模板 input-error 绑定（username/password）保留', () => {
    for (const vm of ["username", "password"]) {
      const block = inputBlock(login, vm)
      expect(block, "login " + vm + " input 开标签未找到").not.toBe('')
      expect(block, "login " + vm + " 丢失 input-error 绑定").toContain(BIND)
    }
  })

  it('不变量 I2：R107 语义绑定 aria-invalid/aria-describedby/v-aria-native 保留', () => {
    for (const vm of ["username", "password"]) {
      const block = inputBlock(login, vm)
      expect(block, "login " + vm + " 未找到").not.toBe('')
      expect(block, "login " + vm + " 丢 :aria-invalid").toContain(ARIA_INVALID)
      expect(block, "login " + vm + " 丢 :aria-describedby").toContain(ARIA_DESC)
      expect(block, "login " + vm + " 丢 v-aria-native").toContain("v-aria-native")
    }
  })

  it('不变量 I3：verify.vue .input-error 范式不回退', () => {
    const rule = styleRule(src(VERIFY), ".input-error")
    expect(rule, "verify .input-error 规则缺失").not.toBe('')
    expect(rule, "verify 范式 border-color:var(--bad) 被改").toMatch(BORDER_BAD)
  })

  it('不变量 I4：signin.vue .code-input.input-error 范式不回退', () => {
    const rule = styleRule(src(SIGNIN), ".code-input.input-error")
    expect(rule, "signin .code-input.input-error 规则缺失").not.toBe('')
    expect(rule, "signin 范式 border-color:var(--bad) 被改").toMatch(BORDER_BAD)
  })

  it('不变量 I5：tokens.css --bad: #ff7b72 原定义不变', () => {
    const tokens = src(TOKENS)
    expect(tokens).toMatch(rx(["--bad", BS + "s*", ":", BS + "s*", "#ff7b72", BS + "s*", ";"]))
  })

  it('不变量 I6：tokens.css 版本三锚点不漂移', () => {
    const tokens = src(TOKENS)
    expect(tokens).toContain("--lyp-token-version: lyp-tokens-v1")
    expect(tokens).toContain("--lyp-r3-version: lyp-tokens-v3-r3")
    expect(tokens).toContain("--lyp-r6-version: lyp-tokens-r6")
  })

  it('不变量 I7：三页业务源码零 --r115- 标记', () => {
    for (const rel of [LOGIN, VERIFY, SIGNIN]) {
      expect(src(rel), rel + " 出现 --r115-").not.toContain("--r115-")
    }
  })

  it('不变量 I8：login .inp 原声明（border/border-radius/font-size）未被删改', () => {
    const inp = styleRule(login, ".inp")
    expect(inp, ".inp 原规则缺失").not.toBe('')
    expect(inp, ".inp 原 border 声明被改").toContain("border: 1rpx solid var(--border)")
    expect(inp, ".inp 原 border-radius 声明被删").toContain("border-radius: 12rpx")
    expect(inp, ".inp 原 font-size 声明被删").toContain("font-size: 26rpx")
  })
})
