// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R580 原生 <button> 键盘可达契约（源码扫描，t533）。
 *
 * uni-app H5 把 <button> 渲染成 <uni-button> 自定义元素（@dcloudio/uni-h5 的
 * Button 组件只透传 onClick / id / class / disabled / loading / plain），
 * 自定义元素既不可聚焦也没有原生键盘激活 —— 键盘用户按 Tab 到不了、按 Enter 没反应。
 * 修复形态与 R561–R579 的伪按钮契约一致：就地追加 role="button" + tabindex="0" +
 * 语义化 aria-label + @keydown.enter / @keydown.space.prevent 复用原 @click handler，
 * 业务 handler 一律不改（键鼠走同一条路径）。
 *
 * 覆盖面：全仓仅有的六处原生 <button>（me.vue ×3、endgame.vue ×2、mail.vue ×1）。
 * 新增原生 <button> 会自动进入本契约，必须同样补齐键盘语义。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath, URL } from 'node:url'

const FILES: Array<[string, string]> = [
  ['me.vue', fileURLToPath(new URL('./me/me.vue', import.meta.url))],
  ['endgame.vue', fileURLToPath(new URL('../subPackages/extra/pages/endgame/endgame.vue', import.meta.url))],
  ['mail.vue', fileURLToPath(new URL('../subPackages/extra/pages/mail/mail.vue', import.meta.url))],
]

describe('R580 原生 <button> 键盘可达（H5 渲染为不可聚焦的 uni-button）', () => {
  for (const [name, path] of FILES) {
    const source = readFileSync(path, 'utf8')

    it(`${name}：每个 <button> 都带 role/tabindex/aria-label，且键盘 handler 复用 @click 表达式`, () => {
      const tags = source.match(/<button\b[^>]*>/g) || []
      expect(tags.length, `${name} 应有原生 <button>`).toBeGreaterThan(0)
      for (const tag of tags) {
        const snippet = tag.slice(0, 160)
        expect(tag, `缺 role="button"：${snippet}`).toContain('role="button"')
        expect(tag, `缺 tabindex="0"：${snippet}`).toContain('tabindex="0"')
        expect(tag, `缺 aria-label：${snippet}`).toMatch(/aria-label=|:aria-label="/)
        const click = tag.match(/@click="([^"]+)"/)?.[1]
        expect(click, `缺 @click：${snippet}`).toBeTruthy()
        expect(tag, `Enter 未复用 @click：${snippet}`).toContain(`@keydown.enter="${click}"`)
        expect(tag, `Space 未复用 @click：${snippet}`).toContain(`@keydown.space.prevent="${click}"`)
      }
    })
  }
})
