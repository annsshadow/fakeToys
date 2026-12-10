// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { statusLabel } from './statusLabels'
import { formatDateTime } from '../utils/datetime'

const KNOWN: Array<[string, string]> = [
  ['draft', '草稿'],
  ['pending', '待处理'],
  ['processing', '处理中'],
  ['running', '运行中'],
  ['active', '生效中'],
  ['inactive', '已停用'],
  ['published', '已发布'],
  ['completed', '已完成'],
  ['complete', '已完成'],
  ['done', '已完成'],
  ['canceled', '已取消'],
  ['cancelled', '已取消'],
  ['rejected', '已退回'],
  ['error', '异常'],
  ['deleted', '已删除'],
  ['suspended', '已挂起'],
  ['disabled', '已停用'],
  ['enabled', '已启用'],
  ['normal', '正常'],
  ['abnormal', '异常'],
]

describe('statusLabel 枚举中文化', () => {
  it('已知生命周期枚举逐项映射为中文', () => {
    for (const [raw, label] of KNOWN) expect(statusLabel(raw), raw).toBe(label)
  })

  it('大小写不敏感并忽略首尾空白', () => {
    expect(statusLabel('ACTIVE')).toBe('生效中')
    expect(statusLabel('  ReJeCtEd ')).toBe('已退回')
  })

  it('未知枚举原样返回，不伪造中文', () => {
    expect(statusLabel('archived')).toBe('archived')
    expect(statusLabel('S3')).toBe('S3')
  })

  it('空值返回空串', () => {
    for (const v of [undefined, null, '', '   ']) expect(statusLabel(v)).toBe('')
  })

  it('非字符串值不抛错', () => {
    expect(statusLabel(0)).toBe('0')
    expect(statusLabel(false)).toBe('false')
  })
})

const processSrc = readFileSync(resolve(import.meta.dirname, '../pages/process/process.vue'), 'utf8')

function bodyOf(src: string, signature: string): string {
  const start = src.indexOf(signature)
  if (start < 0) throw new Error('missing function: ' + signature)
  const open = src.indexOf('{', start + signature.length)
  let depth = 0
  for (let i = open; i < src.length; i++) {
    if (src[i] === '{') depth++
    else if (src[i] === '}' && --depth === 0) return src.slice(open + 1, i)
  }
  throw new Error('unterminated function: ' + signature)
}

describe('process 页状态渲染契约', () => {
  it('列表胶囊与详情抽屉都经 statusLabel，不再直出英文原值', () => {
    expect(processSrc).toContain("import { statusLabel } from '@/services/statusLabels'")
    expect(processSrc).toContain('{{ statusLabel(row.taskStatus || row.workStatus) }}')
    expect(processSrc).not.toContain('{{ (row.taskStatus || row.workStatus) as string }}')
    expect(processSrc).toContain('statusLabel(statusText)')
  })

  it('metaOf 副标题把英文状态转成中文', () => {
    // 函数体是 TS 源码，去掉页面上唯一的类型标注后再交给 new Function 执行。
    const body = bodyOf(processSrc, 'function metaOf(').replace(/: string\[\]/g, '')
    const metaOf = new Function('statusLabel', 'formatDateTime', 'row', body) as (
      label: (v: unknown) => string,
      format: (v?: string) => string,
      row: Record<string, unknown>,
    ) => string
    const text = metaOf(statusLabel, formatDateTime, {
      applicationName: 'OA',
      taskStatus: 'active',
      createTime: '2026-11-20 17:23:24',
    })
    expect(text).toBe('OA · 生效中 · 2026-11-20 17:23')
    expect(text).not.toContain('active')
  })
})
