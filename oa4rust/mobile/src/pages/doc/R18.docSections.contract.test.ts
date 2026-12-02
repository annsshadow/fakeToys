// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t72 / R18 行为级契约：doc.vue 从平铺重组为
 * 「上传入口 → 我的附件（FILE_FILE 上传落点） → 我的文件（文档库 x_file）」三分区。
 * 锚点切片 + 分区内真消费事件与四态 + script 关键逻辑逐字 + 守卫锚点。
 * 删分区 / 交互旁路 / 分区乱序 / script 篡改即变红（R6-F1 / R11-F1）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const P = readFileSync(resolve(import.meta.dirname, './doc.vue'), 'utf8')
const A_OPEN = `<view class="upload-section" role="region" aria-label="上传入口">`
const B_OPEN = `<view class="attach-section" role="region" aria-label="我的附件">`
const C_OPEN = `<view class="files-section" role="region" aria-label="我的文件">`

const script = P.slice(0, P.indexOf('<template>'))

function between(start: string, end: string): string {
  const a = P.indexOf(start)
  if (a < 0) return ''
  const b = P.indexOf(end, a + start.length)
  if (b < 0) return ''
  return P.slice(a, b)
}

describe('t72 R18 内容页三分区契约', () => {
  it('三分区 role=region+aria-label 锚点存在且顺序 上传→附件→文件', () => {
    expect(P, '上传入口分区').toContain(A_OPEN)
    expect(P, '我的附件分区').toContain(B_OPEN)
    expect(P, '我的文件分区').toContain(C_OPEN)
    expect(P.indexOf(A_OPEN)).toBeLessThan(P.indexOf(B_OPEN))
    expect(P.indexOf(B_OPEN)).toBeLessThan(P.indexOf(C_OPEN))
    expect(P.indexOf(C_OPEN)).toBeLessThan(P.indexOf('</template>'))
  })

  it('上传入口区真消费两按钮与 uploading 守卫（非死控件）', () => {
    const upload = between(A_OPEN, B_OPEN)
    expect(upload.length, '上传区锚点切片').toBeGreaterThan(0)
    expect(upload).toContain(`<button class="tool" size="mini"`)
    expect(upload).toContain(`@tap="pickFromAlbumOrCamera"`)
    expect(upload).toContain(`@tap="pickFromFilePicker"`)
    expect(upload).toContain(`:disabled="uploading"`)
  })

  it('我的附件区四态与 downloadAttachment / retry / refresh 真消费', () => {
    const attach = between(B_OPEN, C_OPEN)
    expect(attach.length, '附件区锚点切片').toBeGreaterThan(0)
    expect(attach).toContain(`attachView === 'loading'`)
    expect(attach).toContain(`attachView === 'error'`)
    expect(attach).toContain(`attachView === 'empty'`)
    expect(attach).toContain(`attachRows.length > 0`)
    expect(attach).toContain(`{{ attachError }}`)
    expect(attach).toContain(`@tap="downloadAttachment(row)"`)
    expect(attach).toContain(`@tap="load()"`)
    expect(attach).toContain(`nameOf(row)`)
    expect(attach).toContain(`metaOf(row)`)
    expect(attach).not.toMatch(/(parts\[0\]|parts\[1\]|\.split\(' · '\))/)
  })

  it('我的文件区四态与 downloadAndOpen / retry / refresh 真消费', () => {
    const files = P.slice(P.indexOf(C_OPEN), P.indexOf('</template>'))
    expect(files.length, '文件区锚点切片').toBeGreaterThan(0)
    expect(files).toContain(`filesView === 'loading'`)
    expect(files).toContain(`filesView === 'error'`)
    expect(files).toContain(`filesView === 'empty'`)
    expect(files).toContain(`rows.length > 0`)
    expect(files).toContain(`{{ filesError }}`)
    expect(files).toContain(`@tap="downloadAndOpen(row)"`)
    expect(files).toContain(`@tap="load()"`)
    expect(files).toContain(`nameOf(row)`)
    expect(files).toContain(`metaOf(row)`)
    expect(files).not.toMatch(/(parts\[0\]|parts\[1\]|\.split\(' · '\))/)
  })

  it('script 关键逻辑逐字保留（零改）', () => {
    const anchors = [
      `const rows = ref`, `const attachRows = ref`,
      `filesView = computed`, `attachView = computed`,
      `async function load()`,
      `fileApi.fileList(unique)`, `fileApi.attachmentList(unique)`,
      `async function downloadAndOpen(row: Record<string, unknown>)`,
      `async function downloadAttachment(row: Record<string, unknown>)`,
      `async function doUpload(filePath: string, fileName: string): Promise<void>`,
      `if (uploading.value) return`, `await fileApi.upload(`,
      `function pickFromAlbumOrCamera`, `function pickFromFilePicker`,
    ]
    for (const a of anchors) expect(script, 'script 锚点: ' + a).toContain(a)
  })

  it('守卫锚点保留：梯度/3骨架/5原生button/品牌空态/emoji/无hex', () => {
    expect(P).toContain(`class="page ai-surface-gradient"`)
    expect((P.match(/ai-skeleton-list/g) ?? []).length).toBeGreaterThanOrEqual(3)
    expect((P.match(/<button[^>]*>/g) ?? []).length).toBe(5)
    expect(P).toContain(`class="empty-guide ai-brand-fill"`)
    expect(P).toContain(`empty-guide-link`)
    expect(P).toContain(`📎`)
    expect(P).toContain(`📄`)
    expect(P).not.toMatch(/#[0-9a-fA-F]{6}\b/)
  })
})
