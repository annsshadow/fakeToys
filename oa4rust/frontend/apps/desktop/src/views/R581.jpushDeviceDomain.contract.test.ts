// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R581 设备管理 tab 契约：设备列表必须读设备域（/jpush/device/list，x_jpush_device），
 * 设备卡身份取真实列（platform / token / userId），不再伪造在线状态，删除用真实设备 id。
 *
 * t726：真挂载 JPushApp 需要 sdk/vue-query/session harness（本族范围外），因此保留源码断言并
 * 写明理由；但全部精确字符串改成**格式无关**判据（空白/引号容忍）。
 * 原 ⑥⑦⑧ 三条「对源码做一次性变异」的元测试已删除：它们的反证由本单的外部注入证明覆盖
 * （改坏 JPushApp.vue → 断言精确红 → SHA256 还原）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'JPushApp.vue'), 'utf8')

/** 设备列表来自设备域，而不是 x_jpush 推送通道实体域。 */
function readsDeviceDomain(src: string): boolean {
  return /listDevices:\s*\(\)\s*=>\s*guardEnvelope\(api\.get\(\s*['"]\/jpush\/device\/list['"]\s*\)\)/.test(
    readFileSync(resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts'), 'utf8'),
  )
    && /jpushService\.listDevices\(\)/.test(src)
    && !/jpush_assemble_control\/device\/list\/jpush/.test(src)
}

/** 设备身份取真实列，不再用 x_jpush_device 并不存在的 alias/regId/deviceId。 */
function namesDeviceByIdentity(src: string): boolean {
  return !/\bd\.alias\b/.test(src) && !/\bd\.regId\b/.test(src) && !/\bd\.deviceId\b/.test(src)
    && !src.includes('未知设备')
    && /\bd\.token\b/.test(src) && /\bd\.userId\b/.test(src)
}

/** 不再用 online/isOnline 伪造在线状态，并如实说明设备域不记录在线。 */
function noOnlineClaim(src: string): boolean {
  return !/isOnline/.test(src) && !/\bd\.online\b/.test(src) && !/<span>\s*在线\s*<\/span>/.test(src)
    && /data-testid=["']jpush-device-domain-note["']/.test(src) && /role=["']note["']/.test(src)
}

/** 删除走真实设备 id，确认文案用真实标识（无 undefined 拼接）。 */
function deletesByRealId(src: string): boolean {
  const start = src.search(/async function delDevice\(/)
  if (start < 0) return false
  const end = src.indexOf('\n}', start)
  const body = src.slice(start, end < 0 ? undefined : end)
  return /deviceLabel\(d\)/.test(body)
    && /jpushService\.deleteCoreDevice\(\s*String\(\s*d\.id\s*\?\?\s*''\s*\)\s*\)/.test(body)
    && /deleteCoreDevice:\s*\(id: string\)\s*=>\s*guardEnvelope\(api\.delete\(`\/jpush\/core\/entity\/device\/\$\{encodeURIComponent\(id\)\}`\)\)/.test(
      readFileSync(resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts'), 'utf8'),
    )
    && !/\bd\.alias\b/.test(body) && !/\bd\.regId\b/.test(body) && !/\bd\.deviceId\b/.test(body)
}

/** 平台空值由模板兜底，源码不再出现「未知平台」占位。 */
function noUnknownPlaceholder(src: string): boolean {
  return !src.includes('未知平台')
}

describe('R581 JPush 设备管理读真实设备域与字段', () => {
  it('① loadDevices 读 /jpush/device/list，不再读 x_jpush 通道实体列表', () => {
    expect(source).toMatch(/jpushService\.listDevices\(\)/)
    expect(source).not.toMatch(/jpush_assemble_control\/device\/list\/jpush/)
    expect(source).toMatch(/devices\.value\s*=\s*r\.data\s*\?\?\s*\[\]/)
    expect(readsDeviceDomain(source)).toBe(true)
  })

  it('② 设备卡身份取 platform/token/userId 真实列，不再出现「未知设备」', () => {
    expect(source).toMatch(/String\(\s*d\.token\s*\|\|\s*['"]{2}\s*\)\.slice\(\s*0\s*,\s*12\s*\)/)
    expect(source).toMatch(/\bd\.platform\b/)
    expect(source).toMatch(/\bd\.userId\b/)
    expect(source).not.toContain('未知设备')
    expect(namesDeviceByIdentity(source)).toBe(true)
  })

  it('③ 统计只展示注册设备数，并用 role=note 说明设备域不记录在线状态', () => {
    expect(source).toMatch(/<strong>\s*\{\{\s*devices\.length\s*\}\}\s*<\/strong>\s*<span>\s*注册设备\s*<\/span>/)
    expect(source).toMatch(/data-testid=["']jpush-device-domain-note["']/)
    expect(source).toContain('不记录在线状态')
    expect(noOnlineClaim(source)).toBe(true)
  })

  it('④ 删除用真实设备 id 调 DELETE /jpush/core/entity/device/{id}，确认文案带真实标识', () => {
    expect(source).toMatch(/jpushService\.deleteCoreDevice\(\s*String\(\s*d\.id/)
    expect(source).toMatch(/确定删除设备「\$\{\s*deviceLabel\(d\)\s*\}」？/)
    expect(deletesByRealId(source)).toBe(true)
  })

  it('⑤ 平台空值由模板兜底「—」，源码不含「未知平台」占位', () => {
    expect(source).toMatch(/platformLabel\(\s*d\.platform\s*\)\s*\|\|\s*['"]—['"]/)
    expect(noUnknownPlaceholder(source)).toBe(true)
  })
})
