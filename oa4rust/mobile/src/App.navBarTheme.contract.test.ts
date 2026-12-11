// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
/**
 * H5 导航条主题契约：uni-app 把 pages.json 的 navigationBarBackgroundColor/TextStyle
 * 渲染成 uni-page-head 的内联样式（内联优先级最高，CSS 压不过），所以 App.vue 的
 * applyTheme 必须跟随主题调用 uni.setNavigationBarColor
 * （dark: #080b12/#ffffff，light: #ffffff/#000000）。
 * 反证逐条证明断言不是空转：删调用 / frontColor 写 '#fff' / 改深色底 / 把调用移出 applyTheme 都必须失守。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = fileURLToPath(new URL('.', import.meta.url))
const mobileRoot = resolve(here, '..')
const read = (relative: string) => readFileSync(resolve(mobileRoot, relative), 'utf8')

const APP = read('src/App.vue')
const pagesJson = JSON.parse(read('src/pages.json')) as {
  globalStyle: { navigationBarTextStyle?: string; navigationBarBackgroundColor?: string }
  tabBar: {
    color: string
    selectedColor: string
    backgroundColor: string
    borderStyle: string
    list: { pagePath: string }[]
  }
}

/** NAV_BAR_COLORS 字面量块：颜色断言只针对它，避免误扫样式段。 */
function navColorsBlock(src: string): string {
  const start = src.indexOf('const NAV_BAR_COLORS = {')
  if (start < 0) return ''
  const end = src.indexOf('\n}', start)
  return end < 0 ? src.slice(start) : src.slice(start, end)
}

/** applyTheme 函数体：调用必须在其中（放到 onLaunch 等其他函数里不算）。 */
function applyThemeBody(src: string): string {
  const start = src.indexOf('function applyTheme')
  if (start < 0) return ''
  const end = src.indexOf('\n}\n', start)
  return end < 0 ? src.slice(start) : src.slice(start, end)
}

const FRONT_COLORS = /frontColor:\s*'([^']*)'/g
const SET_CALL = 'uni.setNavigationBarColor({ ...NAV_BAR_COLORS[currentTheme] })'

/** 全部契约检查集中在一处：正向期望空数组，反证期望非空。 */
function navFindings(src: string): string[] {
  const findings: string[] = []
  const body = applyThemeBody(src)
  if (!body) findings.push('找不到 applyTheme')
  if (!body.includes(SET_CALL)) findings.push('applyTheme 内未调用 uni.setNavigationBarColor')
  if (!/try\s*\{[\s\S]*?uni\.setNavigationBarColor[\s\S]*?\}\s*catch/.test(body)) findings.push('调用未被 try/catch 兜住')
  if (!/lastNavHead !== head/.test(body)) findings.push('缺少按 head 身份判断是否变化')
  if (!/getComputedStyle\(head\)\.backgroundColor/.test(body)) findings.push('未检测 uni-page-head 背景是否被重置')
  if (!/navRetryBudget < 1/.test(body)) findings.push('缺少重试上限，可能随 MutationObserver 死循环')
  if (!/if \(!stale\) navRetryBudget = 0/.test(body)) findings.push('生效后未重置重试上限')
  if (!/head\.style\.backgroundColor = NAV_BAR_COLORS\[currentTheme\]\.backgroundColor/.test(body)) findings.push('缺少 H5 内联样式兜底')

  const colors = navColorsBlock(src)
  if (!colors) findings.push('找不到 NAV_BAR_COLORS')
  const fronts = [...colors.matchAll(FRONT_COLORS)].map((match) => match[1])
  if (!fronts.length) findings.push('没有 frontColor')
  for (const front of fronts) if (front !== '#ffffff' && front !== '#000000') findings.push(`非法 frontColor: ${front}`)

  const dark = colors.match(/dark:\s*\{([^}]*)\}/)?.[1] ?? ''
  if (!/frontColor:\s*'#ffffff'/.test(dark)) findings.push('dark 前景不是 #ffffff')
  if (!/backgroundColor:\s*'#080b12'/.test(dark)) findings.push('dark 背景不是 #080b12')
  const light = colors.match(/light:\s*\{([^}]*)\}/)?.[1] ?? ''
  if (!/frontColor:\s*'#000000'/.test(light)) findings.push('light 前景不是 #000000')
  if (!/backgroundColor:\s*'#ffffff'/.test(light)) findings.push('light 背景不是 #ffffff')

  if (!/new MutationObserver\(\(\) => applyTheme\(currentTheme\)\)/.test(src)) findings.push('MutationObserver 路径不再调用 applyTheme')
  return findings
}

describe('App.navBarTheme H5 导航条跟随主题', () => {
  it('① applyTheme 内调用 uni.setNavigationBarColor，且被 try/catch 兜住', () => {
    expect(navFindings(APP)).toEqual([])
  })

  it('② dark 为 #080b12/#ffffff，light 为 #ffffff/#000000', () => {
    const colors = navColorsBlock(APP)
    expect(colors).toContain("dark: { frontColor: '#ffffff', backgroundColor: '#080b12' }")
    expect(colors).toContain("light: { frontColor: '#000000', backgroundColor: '#ffffff' }")
  })

  it('③ frontColor 只出现 uni 规范允许的小写六位 #ffffff / #000000', () => {
    const fronts = [...navColorsBlock(APP).matchAll(FRONT_COLORS)].map((match) => match[1])
    expect(fronts.length).toBeGreaterThan(0)
    expect(fronts.every((front) => front === '#ffffff' || front === '#000000')).toBe(true)
  })

  it('④ MutationObserver 触发的新页面路径仍会重设导航条', () => {
    expect(APP).toMatch(/new MutationObserver\(\(\) => applyTheme\(currentTheme\)\)\.observe\(body/)
    expect(applyThemeBody(APP)).toContain("document.querySelector('.uni-page-head')")
  })

  it('⑤ pages.json 零改动：globalStyle 与 tabBar 仍是定稿值', () => {
    expect(pagesJson.globalStyle.navigationBarBackgroundColor).toBe('#ffffff')
    expect(pagesJson.globalStyle.navigationBarTextStyle).toBe('black')
    expect(pagesJson.tabBar).toMatchObject({
      color: '#5f6b7a',
      selectedColor: '#4f46e5',
      backgroundColor: '#ffffff',
      borderStyle: 'black',
    })
    expect(pagesJson.tabBar.list.map((item) => item.pagePath)).toEqual([
      'pages/index/index',
      'pages/process/process',
      'pages/contacts/contacts',
      'pages/doc/doc',
      'pages/mine/mine',
    ])
  })

  it('⑥ 只在主题/head 变化或背景被重置时调用，且有重试上限', () => {
    const body = applyThemeBody(APP)
    expect(body).toContain('lastNavTheme !== currentTheme || lastNavHead !== head')
    expect(body).toContain('getComputedStyle(head).backgroundColor')
    expect(body).toContain('navRetryBudget < 1')
    expect(body).toContain('if (!stale) navRetryBudget = 0')
  })
})

describe('App.navBarTheme 反证', () => {
  const cases: { name: string; mutate: (src: string) => string; expected: string }[] = [
    {
      name: '删掉调用必须失守',
      mutate: (src) => src.replace(SET_CALL, 'void 0'),
      expected: 'applyTheme 内未调用',
    },
    {
      name: "frontColor 写成 '#fff' 必须失守",
      mutate: (src) => src.replace("frontColor: '#ffffff', backgroundColor: '#080b12'", "frontColor: '#fff', backgroundColor: '#080b12'"),
      expected: '非法 frontColor',
    },
    {
      name: '深色底改浅必须失守',
      mutate: (src) => src.replace("backgroundColor: '#080b12'", "backgroundColor: '#1f2937'"),
      expected: 'dark 背景不是',
    },
    {
      name: '删掉 H5 内联兜底必须失守',
      mutate: (src) => src.replace('head.style.backgroundColor = NAV_BAR_COLORS[currentTheme].backgroundColor', 'void 0'),
      expected: '缺少 H5 内联样式兜底',
    },
    {
      name: '调用移出 applyTheme 必须失守',
      mutate: (src) =>
        src.replace(SET_CALL, 'void 0').replace('applyTheme(uni.getStorageSync(THEME_KEY))', `applyTheme(uni.getStorageSync(THEME_KEY))\n  ${SET_CALL}`),
      expected: 'applyTheme 内未调用',
    },
  ]
  for (const item of cases) {
    it(item.name, () => {
      const mutated = item.mutate(APP)
      expect(mutated).not.toBe(APP)
      expect(navFindings(mutated).join('\n')).toContain(item.expected)
    })
  }
})
