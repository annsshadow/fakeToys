// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

function pageSource(relative: string): string {
  return readFileSync(resolve(import.meta.dirname, relative), 'utf8')
}

describe('移动端写操作防重复 / 防误触（R150）', () => {
  it('日历：新建事件有进行中守卫与禁用态', () => {
    const source = pageSource('calendar/calendar.vue')
    expect(source.split('\n').length).toBeGreaterThan(300)
    expect(source).toContain('const creating = ref(false)')
    expect(source).toContain('if (creating.value) return')
    expect(source).toContain('creating.value = true')
    expect(source).toContain('creating.value = false')
    expect(source).toContain(':class="{ disabled: creating }"')
  })

  it('日历：删除先确认，确认与请求期间不可重入', () => {
    const source = pageSource('calendar/calendar.vue')
    expect(source).toContain('const removing = ref(false)')
    expect(source).toContain('if (!id || removing.value) return')
    const modal = source.indexOf("title: '删除事件'")
    const setBusy = source.indexOf('removing.value = true')
    const api = source.indexOf('calendarApi.coreEventRemove(id)')
    expect(modal).toBeGreaterThan(-1)
    expect(setBusy).toBeGreaterThan(-1)
    expect(api).toBeGreaterThan(-1)
    // 守卫必须先置位再弹确认，确认必须在删除请求之前。
    expect(setBusy).toBeLessThan(modal)
    expect(modal).toBeLessThan(api)
    expect(source).toContain(':class="{ disabled: removing }"')
  })

  it('收藏：删除进行中不可重入且有禁用态', () => {
    const source = pageSource('collect/collect.vue')
    expect(source).toContain('const removingId = ref(')
    expect(source).toContain('if (removingId.value) return')
    expect(source).toContain('removingId.value = row.id')
    expect(source).toContain(`:class="{ disabled: removingId !== '' }"`)
  })

  it('回收站：单条删除与清空共用进行中守卫', () => {
    const source = pageSource('recycle/recycle.vue')
    expect(source).toContain('const busy = ref(false)')
    expect(source.split('busy.value) return').length - 1).toBe(3)
    expect(source.split(':disabled="busy"').length - 1).toBe(3)
  })

  it('收藏：删除先确认，守卫先于弹窗，弹窗先于请求', () => {
    const source = pageSource('collect/collect.vue')
    const guard = source.indexOf('if (removingId.value) return')
    const setBusy = source.indexOf('removingId.value = row.id')
    const modal = source.indexOf("title: '删除收藏'")
    const api = source.indexOf('collectApi.remove(row.id)')
    expect(guard).toBeGreaterThan(-1)
    expect(setBusy).toBeGreaterThan(-1)
    expect(modal).toBeGreaterThan(-1)
    expect(api).toBeGreaterThan(-1)
    // 守卫先置位再弹确认，确认结果必须在删除请求之前处理。
    expect(setBusy).toBeLessThan(modal)
    expect(modal).toBeLessThan(api)
    expect(source).toContain('if (!confirmed) return')
    expect(source.split("removingId.value = ''").length - 1).toBe(1)
  })

  it('流程：确认框打开期间即占住进行中守卫', () => {
    const source = pageSource('process/process.vue')
    // 只截通过/驳回这一段（t1006 之后同一文件还有退回动作，整文件计数会误伤）。
    const section = source.slice(source.indexOf('function act('), source.indexOf('function actRollback'))
    expect(section).toContain('if (!taskId || busy.value) return')
    // 守卫必须在弹窗之前置位，否则确认框打开期间再点一次会叠出第二个弹窗。
    const setBusy = section.indexOf('busy.value = true')
    const modal = section.indexOf('uni.showModal({')
    expect(setBusy).toBeGreaterThan(-1)
    expect(modal).toBeGreaterThan(-1)
    expect(setBusy).toBeLessThan(modal)
    expect(section.split('busy.value = true').length - 1).toBe(1)
    // 取消、弹窗失败、请求结束（含节流命中）四条分支都要复位守卫。
    expect(section.split('busy.value = false').length - 1).toBe(4)
  })

  it('流程：退回动作同样先占守卫、每条失败分支都复位', () => {
    const source = pageSource('process/process.vue')
    const section = source.slice(source.indexOf('function actRollback'))
    const setBusy = section.indexOf('busy.value = true')
    const modal = section.indexOf('uni.showModal({')
    expect(setBusy).toBeGreaterThan(-1)
    expect(modal).toBeGreaterThan(-1)
    expect(setBusy).toBeLessThan(modal)
    // 取消、原因为空、弹窗失败、节流命中、请求结束（finally）五条分支复位。
    expect(section.split('busy.value = false').length - 1).toBe(5)
  })
})
