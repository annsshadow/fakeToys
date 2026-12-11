// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t33 → t34：H5 可发起流程列表优先显示业务名称；t34 起不再显示截断 UUID 副标题，
// 流程名统一经 services/processDisplayName 清洗（内部键 s3-process-<ts>-<rand> 不直出）。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { readableProcessName } from '../../services/processDisplayName'

const source = readFileSync(resolve(__dirname, './start.vue'), 'utf8')
const script = source.match(/<script setup[^>]*>([\s\S]*?)<\/script>/)?.[1] ?? ''

describe('H5 process/start 可发起流程标题契约', () => {
  it('流程选项结构包含独立 name 与 createTime，name 经统一清洗', () => {
    expect(script).toMatch(/Array<\{ id: string; name: string; createTime: string \}>/)
    expect(script).toContain("import { readableProcessName } from '@/services/processDisplayName'")
    expect(script).toMatch(/name: readableProcessName\(row\.name\)/)
    expect(script).toMatch(/id: String\(row\.id \?\? ''\)/)
    expect(script).not.toMatch(/name: String\(row\.name \?\? row\.id \?\? ''\)/)
  })

  it('流程条目用可读名称作主文本，副文本是创建时间而非截断 UUID', () => {
    expect(source).toMatch(/data-testid="h5-start-process-item"/)
    expect(source).toMatch(/data-testid="h5-start-process-name"[\s\S]*?\{\{ p\.name \|\| '未命名流程' \}\}/)
    expect(source).toMatch(/data-testid="h5-start-process-meta"[\s\S]*?\{\{ p\.createTime \}\}/)
    expect(source).not.toMatch(/\{\{ p\.name \|\| p\.id \}\}/)
    expect(source).not.toContain('h5-start-process-id')
    expect(script).not.toContain('function shortProcessId(')
  })

  it('空 ID 行仍被过滤，保持原有加载语义', () => {
    expect(script).toMatch(/\.filter\(\(p\) => p\.id\)/)
  })

  it('正向反证：清洗确实能挡住内部键（若映射退回 String(row.name) 本断言即失败）', () => {
    const rawKey = 's3-process-1795166802579-iom1ys'
    expect(rawKey).toMatch(/s3-process-\d+-/)
    expect(readableProcessName('S3 流程 ' + rawKey)).toBe('S3 流程')
    expect(readableProcessName('S3 流程 ' + rawKey)).not.toMatch(/s3-process-\d+-/)
    expect(readableProcessName(rawKey)).toBe('未命名流程')
  })
})
