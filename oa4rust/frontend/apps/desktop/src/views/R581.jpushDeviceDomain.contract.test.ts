// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R581 设备管理 tab 契约：设备列表必须读设备域（/jpush/device/list，x_jpush_device），
 * 设备卡身份取真实列（platform / token / userId），不再伪造在线状态，删除用真实设备 id。
 *
 * 三条反证都从真实源码文本做一次性变异：先证明变异确实发生，再证明对应守卫会失守。
 *  ⑥ 改回 /jpush_assemble_control/device/list/jpush（x_jpush 推送通道实体域）→ 域守卫必红；
 *  ⑦ 用 alias/regId/deviceId 取名 → 身份守卫必红；
 *  ⑧ 用 online/isOnline 判在线 → 在线守卫必红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'JPushApp.vue'), 'utf8')

/** 设备列表来自设备域，而不是 x_jpush 推送通道实体域。 */
function readsDeviceDomain(src: string): boolean {
  return src.includes("api.get('/jpush/device/list')")
    && !src.includes("api.get('/jpush_assemble_control/device/list/jpush')")
}

/** 设备身份取真实列，不再用 x_jpush_device 并不存在的 alias/regId/deviceId。 */
function namesDeviceByIdentity(src: string): boolean {
  return !src.includes('d.alias') && !src.includes('d.regId') && !src.includes('d.deviceId')
    && !src.includes('未知设备')
    && src.includes('d.token') && src.includes('d.userId')
}

/** 不再用 online/isOnline 伪造在线状态，并如实说明设备域不记录在线。 */
function noOnlineClaim(src: string): boolean {
  return !src.includes('isOnline') && !src.includes('d.online') && !src.includes('<span>在线</span>')
    && src.includes('data-testid="jpush-device-domain-note"') && src.includes('role="note"')
}

/** 删除走真实设备 id，确认文案用真实标识（无 undefined 拼接）。 */
function deletesByRealId(src: string): boolean {
  const start = src.indexOf('async function delDevice(')
  if (start < 0) return false
  const end = src.indexOf('\n}', start)
  const body = src.slice(start, end < 0 ? undefined : end)
  return body.includes('deviceLabel(d)')
    && body.includes('/jpush/core/entity/device/')
    && body.includes('encodeURIComponent(String(d.id')
    && !body.includes('d.alias') && !body.includes('d.regId') && !body.includes('d.deviceId')
}

/** 平台空值由模板兜底，源码不再出现「未知平台」占位。 */
function noUnknownPlaceholder(src: string): boolean {
  return !src.includes('未知平台')
}

describe('R581 JPush 设备管理读真实设备域与字段', () => {
  it('① loadDevices 读 /jpush/device/list，不再读 x_jpush 通道实体列表', () => {
    expect(source).toContain("api.get('/jpush/device/list')")
    expect(source).not.toContain("api.get('/jpush_assemble_control/device/list/jpush')")
    expect(source).toContain('devices.value = r.data ?? []')
    expect(readsDeviceDomain(source)).toBe(true)
  })

  it('② 设备卡身份取 platform/token/userId 真实列，不再出现「未知设备」', () => {
    expect(source).toContain("String(d.token || '').slice(0, 12)")
    expect(source).toContain('d.platform')
    expect(source).toContain('d.userId')
    expect(source).not.toContain('未知设备')
    expect(namesDeviceByIdentity(source)).toBe(true)
  })

  it('③ 统计只展示注册设备数，并用 role=note 说明设备域不记录在线状态', () => {
    expect(source).toContain('<strong>{{ devices.length }}</strong><span>注册设备</span>')
    expect(source).toContain('data-testid="jpush-device-domain-note"')
    expect(source).toContain('不记录在线状态')
    expect(noOnlineClaim(source)).toBe(true)
  })

  it('④ 删除用真实设备 id 调 DELETE /jpush/core/entity/device/{id}，确认文案带真实标识', () => {
    expect(source).toContain('encodeURIComponent(String(d.id')
    expect(source).toContain('确定删除设备「${deviceLabel(d)}」？')
    expect(deletesByRealId(source)).toBe(true)
  })

  it('⑤ 平台空值由模板兜底「—」，源码不含「未知平台」占位', () => {
    expect(source).toContain("platformLabel(d.platform) || '—'")
    expect(noUnknownPlaceholder(source)).toBe(true)
  })

  it('⑥ 反证一：改回 /jpush_assemble_control/device/list/jpush → 域守卫必红', () => {
    expect(readsDeviceDomain(source)).toBe(true)
    const mutated = source.replace("api.get('/jpush/device/list')", "api.get('/jpush_assemble_control/device/list/jpush')")
    expect(mutated).not.toBe(source)
    expect(readsDeviceDomain(mutated)).toBe(false)
  })

  it('⑦ 反证二：用 alias/regId/deviceId 取名 → 身份守卫必红', () => {
    expect(namesDeviceByIdentity(source)).toBe(true)
    const mutated = source.replace(
      "{{ d.platform || '未标注平台' }} · {{ String(d.token || '').slice(0, 12) || '无 Token' }} · {{ d.userId || '未归属用户' }}",
      '{{ d.alias || d.regId || d.deviceId }}',
    )
    expect(mutated).not.toBe(source)
    expect(namesDeviceByIdentity(mutated)).toBe(false)
  })

  it('⑧ 反证三：用 online/isOnline 判在线 → 在线守卫必红', () => {
    expect(noOnlineClaim(source)).toBe(true)
    const mutated = source.replace(
      '<span class="jpush-item__icon" aria-hidden="true">📱</span>',
      '<span class="jpush-item__icon" aria-hidden="true">{{ d.online ? "📱" : "⚫" }}</span>',
    )
    expect(mutated).not.toBe(source)
    expect(noOnlineClaim(mutated)).toBe(false)
  })
})
