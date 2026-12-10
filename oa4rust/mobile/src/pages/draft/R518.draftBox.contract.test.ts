// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
/**
 * R518：H5 草稿箱契约。
 * 正向锁定真实端点、三态、分页口径、删除二次确认与 mine 入口；
 * 反证逐条证明断言不是空转（改错端点 / page 起始 / 删不可恢复提示都必须失守）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = fileURLToPath(new URL('.', import.meta.url))
const mobileRoot = resolve(here, '../../..')
const read = (relative: string) => readFileSync(resolve(mobileRoot, relative), 'utf8')

const pagesJson = JSON.parse(read('src/pages.json')) as {
  pages: { path: string; style?: { navigationBarTitleText?: string } }[]
  tabBar: {
    color: string
    selectedColor: string
    backgroundColor: string
    borderStyle: string
    list: { pagePath: string; text: string }[]
  }
}
const services = read('src/services/index.ts')
const draft = read('src/pages/draft/draft.vue')
const mine = read('src/pages/mine/mine.vue')

const LIST_PATH = '/processplatform/assemble/surface/draft/list/my/paging/${page}/size/${size}'
const DETAIL_PATH = '/processplatform/assemble/surface/draft/${encodeURIComponent(id)}'

function hasDraftEndpoints(src: string): boolean {
  return (
    src.includes(`mapi.post<DraftRow[]>(\`${LIST_PATH}\``) &&
    src.includes(`mapi.get<Record<string, unknown>>(\`${DETAIL_PATH}\`)`) &&
    src.includes(`mapi.delete<never>(\`${DETAIL_PATH}\``)
  )
}

function draftApiBlock(src: string): string {
  const start = src.indexOf('export const draftApi = {')
  if (start < 0) return ''
  const end = src.indexOf('\n}', start)
  return end < 0 ? '' : src.slice(start, end + 2)
}

function pageStartsAtOne(src: string): boolean {
  return (
    src.includes('const PAGE_SIZE = 20') &&
    src.includes('const page = ref(1)') &&
    src.includes('draftApi.listMine(page.value, PAGE_SIZE)')
  )
}

function usesEnvelopeCount(src: string): boolean {
  return src.includes('res.count') && src.includes('Math.ceil(total.value / PAGE_SIZE)')
}

function hasDeleteConfirm(src: string): boolean {
  return /uni\.showModal\(\{[\s\S]{0,240}?删除后不可恢复/.test(src)
}

function hasDeleteRefresh(src: string): boolean {
  return /await draftApi\.remove\(id\)[\s\S]{0,240}?await load\(\)/.test(src)
}

describe('R518 H5 草稿箱', () => {
  it('① 注册草稿页，tabBar 保持 t68 定稿不变', () => {
    expect(pagesJson.pages.map((p) => p.path)).toContain('pages/draft/draft')
    expect(pagesJson.pages.find((p) => p.path === 'pages/draft/draft')?.style?.navigationBarTitleText).toBe('草稿箱')
    expect(pagesJson.tabBar.color).toBe('#5f6b7a')
    expect(pagesJson.tabBar.selectedColor).toBe('#4f46e5')
    expect(pagesJson.tabBar.backgroundColor).toBe('#ffffff')
    expect(pagesJson.tabBar.borderStyle).toBe('black')
    expect(pagesJson.tabBar.list.map((item) => item.pagePath)).toEqual([
      'pages/index/index',
      'pages/process/process',
      'pages/contacts/contacts',
      'pages/doc/doc',
      'pages/mine/mine',
    ])
  })

  it('② services 只新增 listMine/get/remove 三个草稿端点', () => {
    expect(services).toContain('export const draftApi = {')
    expect(hasDraftEndpoints(services)).toBe(true)
    expect(services).toContain('draft: draftApi,')
    // 不加 save：草稿箱是只读+删除入口，保存仍在流程发起页。
    expect(draftApiBlock(services)).not.toBe('')
    expect(draftApiBlock(services)).not.toMatch(/\bsave:/)
  })

  it('③ 三态齐备：骨架 / 空态 / 错误带重试', () => {
    expect(draft).toContain('ai-skeleton-list')
    expect(draft).toContain('暂无保存的草稿')
    expect(draft).toContain('o2-error-banner')
    expect(draft).toContain('aria-label="重试加载草稿"')
    expect(draft).toContain("describeLoadError('加载草稿失败', e)")
    expect(draft).toContain('v-else-if="loaded && !rows.length && !loadError"')
  })

  it('④ 分页 page 从 1 开始、size 固定 20、总数取信封 count', () => {
    expect(pageStartsAtOne(draft)).toBe(true)
    expect(usesEnvelopeCount(draft)).toBe(true)
    expect(draft).toContain('共 ${total.value} 条 · 第 ${page.value} / ${pageCount.value} 页')
    expect(draft).toContain(':disabled="!hasNext || loading"')
  })

  it('⑤ 删除先二次确认且成功后刷新当前页', () => {
    expect(hasDeleteConfirm(draft)).toBe(true)
    expect(hasDeleteRefresh(draft)).toBe(true)
    expect(draft).toContain('删除后不可恢复，已填写的表单内容会一并丢失。')
  })

  it('⑥ 「我的」页草稿箱入口键盘可达', () => {
    const entry = mine.split('\n').find((line) => line.includes('aria-label="草稿箱"'))
    expect(entry, 'mine.vue 应有草稿箱入口').toBeTruthy()
    expect(entry).toContain('role="button"')
    expect(entry).toContain('tabindex="0"')
    expect(entry).toContain('@tap="goDrafts"')
    expect(entry).toContain('@keydown.enter.prevent="goDrafts"')
    expect(entry).toContain('@keydown.space.prevent="goDrafts"')
    expect(mine).toContain("uni.navigateTo({ url: '/pages/draft/draft' })")
  })

  it('反证 ① 端点路径改错必须失守', () => {
    const mutated = services.replace('draft/list/my/paging/${page}/size/${size}', 'draft/list/my/paging/1/size/20')
    expect(mutated).not.toBe(services)
    expect(hasDraftEndpoints(mutated)).toBe(false)
  })

  it('反证 ② page 起始改成 0 必须失守', () => {
    const mutated = draft.replace('const page = ref(1)', 'const page = ref(0)')
    expect(mutated).not.toBe(draft)
    expect(pageStartsAtOne(mutated)).toBe(false)
  })

  it('反证 ③ 删掉「删除后不可恢复」必须失守', () => {
    const mutated = draft.replace('删除后不可恢复，已填写的表单内容会一并丢失。', '')
    expect(mutated).not.toBe(draft)
    expect(hasDeleteConfirm(mutated)).toBe(false)
  })
})
