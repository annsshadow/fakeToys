// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t539 分包第二批闭环守卫。
 *
 * rank / skins / verify 等已从主包迁入 subPackages/extra；t881 起 share 单独成包。
 * 迁移的失效方式都是
 * 「结构对但引用旧」：pages.json 还注册主包路径、某个跳转点还写老地址、
 * 分包下载失败时静默无响应。这些都不会让构建报错，只会让用户点不开页面。
 * 这里把它们变成结构约束。
 */
import { describe, it, expect } from 'vitest'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'

const SRC = join(__dirname, '..')
const ROOT = 'subPackages/extra'
const MOVED = [
  'mail',
  'rank',
  'skins',
  'verify',
  'endgame',
  'signin',
  'mastery',
  'shop',
  'announcements',
  'gems',
  'enemies',
  'skills',
] as const
const SHARE_ROOT = 'subPackages/share'
const pages = JSON.parse(readFileSync(join(SRC, 'pages.json'), 'utf-8'))

function collectSources(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, name.name)
    if (name.isDirectory()) collectSources(full, out)
    else if (/\.(vue|ts)$/.test(name.name) && !name.name.endsWith('.test.ts')) out.push(full)
  }
  return out
}

/** 主包源码（排除 subPackages 自身与测试文件）。 */
function collectMainSources(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, name.name)
    if (name.isDirectory()) {
      if (full === join(SRC, 'subPackages')) continue
      collectMainSources(full, out)
    } else if (/\.(vue|ts)$/.test(name.name) && !name.name.endsWith('.test.ts')) out.push(full)
  }
  return out
}

/** 从 `uni.navigateTo({` 的 `{` 起做括号配平，返回整段调用文本。 */
function navigateBlocks(src: string): string[] {
  const blocks: string[] = []
  let from = 0
  for (;;) {
    const at = src.indexOf('uni.navigateTo({', from)
    if (at < 0) break
    let i = src.indexOf('{', at)
    let depth = 0
    for (; i < src.length; i++) {
      const ch = src[i]
      if (ch === '{') depth++
      else if (ch === '}') {
        depth--
        if (depth === 0) break
      }
    }
    blocks.push(src.slice(at, i + 1))
    from = i + 1
  }
  return blocks
}

describe('t539 分包第二批闭环', () => {
  it('三个页面都只在 subPackages/extra 注册，主包不再注册', () => {
    const main = (pages.pages as { path: string }[]).map((p) => p.path)
    const extra = (pages.subPackages ?? []).find((p: { root: string }) => p.root === ROOT)
    expect(extra).toBeTruthy()
    const sub = (extra.pages as { path: string }[]).map((p) => p.path)
    for (const name of MOVED) {
      expect(main, `${name} 不得留在主包`).not.toContain(`pages/${name}/${name}`)
      expect(sub, `${name} 必须在分包`).toContain(`pages/${name}/${name}`)
    }
    // t881：share 独立成包，落地页既不在主包也不在 extra。
    expect(main, 'share 不得留在主包').not.toContain('pages/share/share')
    const share = (pages.subPackages ?? []).find((p: { root: string }) => p.root === SHARE_ROOT)
    expect(share, 'share 独立分包必须存在').toBeTruthy()
    expect((share.pages as { path: string }[]).map((p) => p.path)).toContain('pages/share/share')
    // t888：旧分享卡片有 30 天 TTL，extra 必须保留旧路径的兼容入口……
    expect(sub, '旧分享路径必须保留兼容入口').toContain('pages/share/share')
    const shim = readFileSync(join(SRC, ROOT, 'pages', 'share', 'share.vue'), 'utf-8')
    // ……但只能是重定向壳：不得把落地页的解析/网络/状态逻辑复制回来。
    expect(shim, '旧路径必须是重定向壳').toContain('redirectTo')
    expect(shim, '旧路径不得复制落地页逻辑').not.toMatch(/@\/api\/client|@\/store\/game|shareLanding/)
  })

  it('首页 preloadRule 预载分包（否则首进要等下载）', () => {
    const rule = pages.preloadRule?.['pages/index/index']
    expect(rule).toBeTruthy()
    expect(rule.packages).toContain(ROOT)
    // 口径：只 index → 分包，不给其它页面加预载。
    expect(Object.keys(pages.preloadRule ?? {})).toEqual(['pages/index/index'])
  })

  it('页面文件只在分包路径存在，旧主包目录已删除', () => {
    for (const name of MOVED) {
      expect(existsSync(join(SRC, ROOT, 'pages', name, `${name}.vue`))).toBe(true)
      expect(existsSync(join(SRC, 'pages', name))).toBe(false)
    }
    expect(existsSync(join(SRC, SHARE_ROOT, 'pages', 'share', 'share.vue'))).toBe(true)
    expect(existsSync(join(SRC, 'pages', 'share'))).toBe(false)
  })

  it('没有残留指向主包旧地址的跳转/分享路径', () => {
    const offenders: string[] = []
    const roots = ((pages.subPackages ?? []) as { root: string }[]).map((p) => p.root)
    for (const file of collectSources(SRC)) {
      const src = readFileSync(file, 'utf-8')
      for (const name of [...MOVED, 'share']) {
        const needle = `/pages/${name}/${name}`
        let from = 0
        for (;;) {
          const at = src.indexOf(needle, from)
          if (at < 0) break
          // 合法：紧跟在某个分包 root 之后（subPackages/extra 或 subPackages/share）。
          if (!roots.some((root) => src.slice(0, at).endsWith(`/${root}`))) {
            offenders.push(`${file}: ${needle}`)
          }
          from = at + 1
        }
      }
    }
    expect(offenders).toEqual([])
  })

  it('指向分包页面的 navigateTo 都带 fail 提示（下载失败不静默/不白屏）', () => {
    const missing: string[] = []
    for (const file of collectSources(SRC)) {
      const src = readFileSync(file, 'utf-8')
      for (const block of navigateBlocks(src)) {
        if (block.includes(`/${ROOT}/pages/`) && !/fail\s*:/.test(block)) missing.push(file)
      }
    }
    expect(missing).toEqual([])
  })

  it('主包源码不得反向 import 分包页面', () => {
    const offenders: string[] = []
    for (const file of collectMainSources(SRC)) {
      const src = readFileSync(file, 'utf-8')
      if (/(?:from|import)\s*\(?\s*['"][^'"]*subPackages\//.test(src)) offenders.push(file)
    }
    expect(offenders).toEqual([])
  })

  it('ShareChallengeCard 留在主包共享位置，battle 从共享处引用', () => {
    expect(existsSync(join(SRC, 'components', 'share', 'ShareChallengeCard.vue'))).toBe(true)
    const battle = readFileSync(join(SRC, 'pages', 'battle', 'battle.vue'), 'utf-8')
    expect(battle).toContain("from '@/components/share/ShareChallengeCard.vue'")
    expect(battle).not.toContain('pages/share/ShareChallengeCard')
  })
})
