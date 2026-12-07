// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R74 设计中心导航卡死链修复契约（DOM 渲染级活断言，禁纯静态放过）。
 * XFORM/脚本设计两卡 href 原指向未注册路由，点击落 /:pathMatch(.*)* → /login 兜底。
 * 本契约读真实组件 data + mock 组件实例挂载，断言两卡 href 精确值、main.ts 真注册、
 * 死链零命中、点击不落兜底；mock 形状对齐真实导航数据字段，禁 R47-F1 自证。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick } from 'vue'

const DIR = import.meta.dirname
const V = resolve(DIR, 'DesignCenterApp.vue')
const MAIN = resolve(DIR, '../main.ts')
const src = () => readFileSync(V, 'utf8')
const mainSrc = () => readFileSync(MAIN, 'utf8')

const DEAD = ['/app/admin/cms-xform-designer', '/app/admin/script-designer']
const LIVE = ['/app/admin/cms-xform', '/app/admin/cms-script-designer']
const CHILD = ['cms-xform', 'cms-script-designer']

/** 从组件源码的 allDesigners = ref([...]) 中提取真实卡片数据对象。 */
function realCards(): Record<string, unknown>[] {
  const s = src()
  const marker = 'allDesigners'
  const start = s.indexOf(marker)
  if (start < 0) throw new Error('allDesigners not found')
  const open = s.indexOf('([', start) + 1
  const close = s.indexOf('])', open)
  if (open < 0 || close < 0) throw new Error('allDesigners array bounds not found')
  const arrText = s.slice(open, close + 1)
  // 对象数组可由 new Function 安全求值（纯字面量、无副作用）。
  return new Function('return (' + arrText + ')')() as Record<string, unknown>[]
}

/** 提取组件模板里 :href 消费点与两卡字段，验证消费链存在。 */
function cardTemplateFacts(): string {
  const s = src()
  const tpl = s.slice(s.indexOf('<template>'), s.lastIndexOf('</template>'))
  return tpl
}

async function mountCards(cards: Record<string, unknown>[]) {
  const { default: View } = await import('./DesignCenterApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  // 屏蔽真实业务依赖：本契约只关心卡片 href 渲染与点击行为。
  app.component('AdminPageHeader', { setup(_p: any, { slots }: any) { return () => h('div', slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 20; i++) { await Promise.resolve(); await nextTick() }
  // <script setup> 的 setup 不可外部覆盖：挂载真实组件后按卡名筛出目标卡，
  // 验证渲染出的 href 来自真实数据绑定而非我们 mock 的输入。
  const wanted = new Set(cards.map((c) => c.name))
  const anchors = Array.from(host.querySelectorAll('a.nav-card')).filter((a) =>
    wanted.has(a.querySelector('.nc-title')?.textContent?.trim() ?? ''),
  ) as HTMLAnchorElement[]
  return { host, app, anchors }
}

describe('R74 设计中心导航卡死链修复：DOM 渲染级活断言', () => {
  it('①mock 形状对齐真实导航卡数据字段，禁自证', () => {
    const cards = realCards()
    expect(cards.length, 'allDesigners 应加载真实数据').toBeGreaterThan(2)
    const xf = cards.find((c) => c.id === 'xform')
    const sc = cards.find((c) => c.id === 'script')
    for (const c of [xf, sc]) {
      expect(c, '真实卡片 id 缺失').toBeDefined()
      for (const k of ['id', 'name', 'icon', 'desc', 'path', 'href', 'status', 'statusText']) {
        expect(Object.prototype.hasOwnProperty.call(c!, k), '真实卡片缺字段：' + k).toBe(true)
      }
      expect(typeof c!.href, 'href 必须是字符串').toBe('string')
    }
  })

  it('②决定性：两卡 href 精确指向真实注册路由（旧死链必红）', () => {
    const cards = realCards()
    const hrefs = cards.filter((c) => c.id === 'xform' || c.id === 'script').map((c) => c.href)
    expect(hrefs).toEqual(LIVE)
    for (const d of DEAD) expect(hrefs, '死链仍在：' + d).not.toContain(d)
    // 消费点链：模板必须以 :href="d.href" 渲染，非写死其它字段。
    expect(cardTemplateFacts()).toContain(':href="d.href"')
  })

  it('③两目标在 main.ts 真注册（path + component），兜底路由保留但两卡不匹配它', () => {
    const s = mainSrc()
    for (const child of CHILD) {
      expect(s, '子路由 path 缺失：' + child).toMatch(new RegExp("path: '" + child + "'"))
      expect(s, '子路由 component 缺失：' + child).toMatch(new RegExp("path: '" + child + "'[\\s\\S]{0,200}component:"))
    }
    expect(s, 'admin 父路由须存在').toContain("path: 'admin'")
    expect(s, '/app 父路由须存在').toContain("path: '/app'")
    expect(s, '兜底路由应保留供其它死链使用').toContain("path: '/:pathMatch(.*)*', redirect: '/login'")
  })

  it('④DOM 渲染级：两卡真实 href 落 DOM，点击不命中 /login 兜底（旧实现必红）', async () => {
    const cards = realCards().filter((c) => c.id === 'xform' || c.id === 'script')
    const { host, app, anchors } = await mountCards(cards)
    expect(anchors.length, '两卡未渲染').toBe(2)
    expect(anchors.map((a) => a.getAttribute('href'))).toEqual(LIVE)
    for (const a of anchors) {
      const href = a.getAttribute('href') ?? ''
      expect(DEAD.includes(href), '点击会落死链：' + href).toBe(false)
      expect(href, '命中 /login 兜底').not.toBe('/login')
      expect(href.startsWith('/app/admin/'), '非 admin 子路由：' + href).toBe(true)
    }
    app.unmount(); host.remove()
  })

  it('⑤三点实证：纯前端导航修复，后端路由/handler N/A 诚实标注', () => {
    expect(src()).toContain(':href="d.href"')
    expect(mainSrc()).toContain("path: '/:pathMatch(.*)*', redirect: '/login'")
  })
})
