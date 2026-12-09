// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 浏览详情错误态契约：详情失败写内联错误（不再只弹 toast），
 * 过期响应仍先被 detailGate 丢弃，重试复用最后一次打开的行。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'browse.vue'), 'utf8')
const openStart = source.indexOf('async function open(')
const openBody = source.slice(openStart, source.indexOf('function retryDetail', openStart))

describe('移动端浏览详情错误态', () => {
  it('详情失败写内联错误态，过期响应仍先被 detailGate 丢弃', () => {
    expect(source).toContain('const detailError = ref(')
    const catchBlock = openBody.slice(openBody.indexOf('catch ('), openBody.indexOf('finally'))
    const guard = catchBlock.indexOf('if (!detailGate.isLatest(token)) return')
    expect(guard).toBeGreaterThan(-1)
    expect(catchBlock.indexOf('detailError.value =')).toBeGreaterThan(guard)
    expect(catchBlock).not.toContain('uni.showToast')
  })

  it('错误态有键盘可达的重试入口，重试的是最后一次打开的行', () => {
    expect(source).toContain('const lastDetailRow = ref<Row | null>(null)')
    expect(source).toContain('function retryDetail(): void {')
    expect(source).toContain('if (lastDetailRow.value) void open(lastDetailRow.value)')
    expect(source).toContain('v-if="detailError && !detailLoading"')
    expect(source).toContain('@tap="retryDetail"')
    expect(source).toContain('@keydown.enter="retryDetail"')
    expect(source).toContain('@keydown.space.prevent="retryDetail"')
  })
})
