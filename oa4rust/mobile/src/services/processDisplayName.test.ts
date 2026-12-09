// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { readableProcessName } from './processDisplayName'

describe('readableProcessName 流程展示名清洗', () => {
  it('剥离内部键，只保留可读前缀', () => {
    expect(readableProcessName('S3 流程 s3-process-1795166802579-iom1ys')).toBe('S3 流程')
    expect(readableProcessName('采购审批 abc-process-42-x9')).toBe('采购审批')
  })

  it('整串就是内部键时走中文兜底', () => {
    expect(readableProcessName('s3-process-1795166802579-iom1ys')).toBe('未命名流程')
    expect(readableProcessName('foo-bar-process-1-x')).toBe('未命名流程')
  })

  it('无内部键时原样保留（仅去首尾空白）', () => {
    expect(readableProcessName('  采购审批流程  ')).toBe('采购审批流程')
    expect(readableProcessName('OA 报销')).toBe('OA 报销')
  })

  it('null / undefined / 空串 / 非字符串都兜底', () => {
    for (const v of [null, undefined, '', '   ', 0, {}, []]) expect(readableProcessName(v)).toBe('未命名流程')
  })

  it('大小写不敏感并合并多余空白', () => {
    expect(readableProcessName('S3 流程  S3-PROCESS-1795166802579-IOM1YS  审批')).toBe('S3 流程 审批')
    expect(readableProcessName('S3 流程 s3-process-1-a s3-process-2-b')).toBe('S3 流程')
  })
})
