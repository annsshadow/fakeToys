// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t29：详情分区标题必须与数据源一致；应用名空值统一兜底；原始键不得直出。
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'process.vue'), 'utf8')
const template = source.slice(source.indexOf('<template>'), source.indexOf('</template>'))
const detail = template.slice(template.indexOf('aria-label="流程详情"'))

/** 按 detail-sec 切分详情抽屉，返回「分区标题 -> 该分区源码」。 */
function sections(): Record<string, string> {
  const chunks = detail.split('<view class="detail-sec">').slice(1)
  const out: Record<string, string> = {}
  for (const chunk of chunks) {
    const title = chunk.match(/<view class="sec-title">([^<]+)<\/view>/)?.[1] ?? ''
    out[title] = chunk
  }
  return out
}

describe('process 详情分区标题与数据源一致（t29）', () => {
  it('附件分区承载 detailAttachments，人员 / 组织分区不再承载附件', () => {
    const s = sections()
    const people = s['人员 / 组织']
    expect(people, '缺少「人员 / 组织」分区').toBeTruthy()
    expect(people).not.toContain('detailAttachments')
    expect(people).not.toContain("textOf(a, ['name', 'id']")
    expect(people).toContain('personOrgRows')
    const attach = s['附件']
    expect(attach, '缺少「附件」分区').toBeTruthy()
    expect(attach).toContain('v-if="detailAttachments.length === 0"')
    expect(attach).toContain('v-for="(a, ai) in detailAttachments"')
    expect(attach).toContain("textOf(a, ['name', 'id'], '附件')")
  })

  it('人员 / 组织只读真实字段并显式空态', () => {
    expect(source).toContain("keys: ['person']")
    expect(source).toContain("keys: ['creatorPersonName']")
    expect(source).toContain("keys: ['creatorUnitName']")
    expect(source).toContain('v-if="personOrgRows.length === 0" class="sec-empty">—')
  })

  it('表单数据分区真实渲染 detailDataRows（删掉分区即红，不只测取数）', () => {
    const data = sections()['表单数据']
    expect(data, '缺少「表单数据」分区').toBeTruthy()
    expect(data).toContain('v-if="detailDataRows.length === 0"')
    expect(data).toContain('v-for="d in detailDataRows"')
    expect(data).toContain('{{ d.text }}')
    expect(data).toContain('无表单数据')
  })

  it('时间分区只列流程号，流程信息分区才列流转记录与工作日志', () => {
    const s = sections()
    expect(s['时间']).toContain('流程号')
    expect(s['时间']).not.toContain('detailAttachments')
    expect(s['流程信息']).toContain('detailRecords')
    expect(s['流程信息']).toContain('detailWorklogs')
  })
})

async function extracted(startSig: string, endSig: string, names: string[]): Promise<Record<string, any>> {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf(startSig)
  const end = body.indexOf(endSig, start)
  expect(start).toBeGreaterThan(-1)
  expect(end).toBeGreaterThan(start)
  const snippet = (
    await transformWithEsbuild(body.slice(start, end), 't29-process.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    workIdOf: (row: any) => row.work || row.workId || row.id,
  }
  vm.createContext(sandbox)
  new vm.Script(`${snippet}\nmodule.exports = { ${names.join(', ')} }`).runInContext(sandbox)
  return sandbox.module.exports
}
const { applicationNameOf, titleOf } = await extracted('function isRawProcessKey', 'function metaOf', [
  'applicationNameOf',
  'titleOf',
])

describe('应用名称空值统一兜底（t29）', () => {
  it('空串/空白/缺失都收敛为「未命名应用」', () => {
    for (const v of ['', '   ', undefined, null]) expect(applicationNameOf(v)).toBe('未命名应用')
  })

  it('真实名称去首尾空白后原样保留', () => {
    expect(applicationNameOf(' OA 审批 ')).toBe('OA 审批')
  })

  it('详情 KV 不再对应用名称混用「—」', () => {
    expect(template).toContain('{{ detailSummary.applicant }}')
    expect(template).not.toMatch(/detailSummary\.applicant\s*\|\|\s*'—'/)
  })
})

describe('原始键不直出（t29）', () => {
  const raws = [
    'start:work-reject-1795166604176-hjstke',
    'work-reject-1795166604176-hjstke',
    'probe-w-1795102580411-scqxm4',
  ]

  it('列表与详情标题都经 titleOf，不直出 title 字段', () => {
    expect(template).toContain('{{ titleOf(row, i) }}')
    expect(template).toContain('{{ detailTitle }}')
    expect(template).not.toMatch(/\{\{\s*(?:row\.)?title\s*\}\}/)
  })

  it('这些原始键作为 title 时全部回退为可读且非空的标题', () => {
    for (const raw of raws) {
      const out = titleOf({ title: raw, work: '1c1cd4c2-0e3f-4a24-9c2b-0a9b1e163700' }, 0)
      expect(out, raw).not.toBe('')
      for (const frag of ['start:', 'work-reject-', 'probe-w-']) expect(out, raw).not.toContain(frag)
    }
  })

  it('内嵌原始键的标题也不放行', () => {
    expect(titleOf({ title: '审批 start:work-reject-123' }, 2)).toBe('流程 #3')
  })
})
