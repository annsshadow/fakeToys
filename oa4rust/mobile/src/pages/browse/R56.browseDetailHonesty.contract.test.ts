// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R56（t206）行为级契约：browse.vue CMS 栏目详情诚实降级。
 * 旧实现拿栏目名当全文 query 调 documentSearch，合成 {文档数,栏目,首篇} 假指标——
 * 数据模型 x_cms_document 无 column_id，栏目与文档无关联，伪指标补不了真值（R16c）。
 * 新实现只用 columnList 真实栏目行的真返回字段（name/description/status/createTime），
 * 禁合成文档数/首篇；空值给诚实说明而非假数值/破折号。
 * 行为级活断言：从源码提取 nameOf/descOf/cms 分支真实代码用 new Function 执行，
 * mock 真实栏目信封（精确 8 列，禁塞文档数/首篇自证 R47-F1）；双向反证 + CAS 变异必红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { statusLabel } from '../../services/statusLabels'

const P = readFileSync(resolve(import.meta.dirname, './browse.vue'), 'utf8')
const script = P.slice(0, P.indexOf('<template>'))
const SERVICES = readFileSync(resolve(import.meta.dirname, '../../services/index.ts'), 'utf8')
const ROUTES = readFileSync(resolve(import.meta.dirname, '../../../../backend/crates/cms_assemble_control/src/routes.rs'), 'utf8')
const DOC_HANDLER = readFileSync(resolve(import.meta.dirname, '../../../../backend/crates/cms_assemble_control/src/lib.rs'), 'utf8')
const SEARCH_SQL = readFileSync(resolve(import.meta.dirname, '../../../../backend/crates/search/src/lib.rs'), 'utf8')
const COLUMN_SRC = readFileSync(resolve(import.meta.dirname, '../../../../backend/crates/cms_core_entity/src/lib.rs'), 'utf8')

function between(source: string, start: string, end: string): string {
  const a = source.indexOf(start)
  const b = source.indexOf(end, a + 1)
  expect(a, 'missing start anchor: ' + start).toBeGreaterThanOrEqual(0)
  expect(b, 'missing end anchor: ' + end).toBeGreaterThan(a)
  return source.slice(a, b)
}

const CMS_ANCHOR = '// R56 CMS 栏目详情：只用 columnList 真实行字段，禁合成文档数/首篇（R16c）'
const cmsStart = script.indexOf(CMS_ANCHOR)
function bodyOf(source: string, start: string, end: string): string {
  const a = source.indexOf(start)
  expect(a, 'missing function anchor: ' + start).toBeGreaterThanOrEqual(0)
  const b = source.indexOf(end, a + start.length)
  expect(b).toBeGreaterThan(a)
  return source.slice(a + start.length, b)
}
const nameOfBody = bodyOf(script, 'function nameOf(r: Row): string {', '\n}')
const descOfBody = bodyOf(script, 'function descOf(r: Row): string {', '\n}')

/** 用源码真实 nameOf/descOf/cms 分支构造可执行详情函数（行为级，非同义反复）。 */
function buildCmsDetail(r: Record<string, unknown>): Record<string, unknown> {
  expect(cmsStart, '缺 R56 cms 分支锚点注释').toBeGreaterThanOrEqual(0)
  const bodyStart = script.indexOf('\n', cmsStart) + 1
  const bodyEnd = script.indexOf('\n    }\n    if (!detailGate.isLatest', cmsStart)
  expect(bodyEnd, '缺 cms 分支结束锚点').toBeGreaterThan(bodyStart)
  const cmsCode = script.slice(bodyStart, bodyEnd)
  const fnBody = 'const nameOf = function(r) { ' + nameOfBody + ' };'
    + ' const descOf = function(r) { ' + descOfBody + ' };'
    + ' var fetched; ' + cmsCode + ';\n return fetched;'
  return new Function('r', 'statusLabel', fnBody)(r, statusLabel) as Record<string, unknown>
}

/** 与后端 x_cms_column SELECT 真返回 8 列严格一致，禁塞文档数/首篇自证（R47-F1）。 */
function realColumnRow() {
  return {
    id: 'col-1',
    name: '新闻栏目',
    parentId: '0',
    sortOrder: 1,
    description: '新闻类文档栏目',
    status: 'enabled',
    createTime: '2026-01-01 10:00:00',
    updateTime: '2026-01-02 11:00:00',
  }
}

describe('R56 browse CMS 栏目详情诚实降级（行为级活断言）', () => {
  it('mock 精确真实栏目 8 列信封，禁塞文档数/首篇/count 自证（R47-F1）', () => {
    const row = realColumnRow()
    expect(Object.keys(row).sort()).toEqual(
      ['createTime', 'description', 'id', 'name', 'parentId', 'sortOrder', 'status', 'updateTime'].sort()
    )
    expect(row).not.toHaveProperty('文档数')
    expect(row).not.toHaveProperty('首篇')
    expect(row).not.toHaveProperty('count')
  })

  it('三点实证：columnList 门面真端点 + 路由注册 + handler SELECT 真列含 description/status/createTime', () => {
    expect(SERVICES).toContain("'/cms/core/entity/column/list'")
    expect(COLUMN_SRC).toContain('"/cms/core/entity/column/list"')
    expect(COLUMN_SRC).toContain('get(cms_entity_column_list)')
    expect(COLUMN_SRC).toContain('description, status, create_time::text AS createTime')
    expect(COLUMN_SRC).toContain('FROM x_cms_column WHERE deleted_at IS NULL')
  })

  it('三点实证：documentSearch 链仅 id/title/content/rank、SQL 无 column_id——伪指标补不了真值', () => {
    expect(SERVICES).toContain("'/cms_assemble_control/document/search'")
    expect(ROUTES).toContain('.route("/cms_assemble_control/document/search", get(document_search))')
    expect(DOC_HANDLER).toContain('pub async fn document_search(')
    expect(DOC_HANDLER).toContain(
      'search::search_documents_smart(&pool, &query, limit, &session.person_unique, admin)'
    )
    expect(DOC_HANDLER).toContain('("id".to_string(), Value::String(doc.id.clone()))')
    expect(DOC_HANDLER).toContain('"title".to_string()')
    expect(DOC_HANDLER).toContain('"rank".to_string()')
    expect(SEARCH_SQL).toContain('FROM x_cms_document')
    expect(SEARCH_SQL).toContain('websearch_to_tsquery')
    const selectSeg = between(SEARCH_SQL, 'SELECT', 'FROM x_cms_document')
    expect(selectSeg).not.toMatch(/column_id/i)
  })

  it('cms 分支不再调 documentSearch、不再合成文档数/首篇/list.length 伪指标', () => {
    const bodyStart = script.indexOf('\n', cmsStart) + 1
    const bodyEnd = script.indexOf('\n    }\n    if (!detailGate.isLatest', cmsStart)
    const cmsCode = script.slice(bodyStart, bodyEnd)
    expect(cmsCode).not.toContain('documentSearch')
    expect(cmsCode).not.toContain('文档数')
    expect(cmsCode).not.toContain('首篇')
    expect(cmsCode).not.toContain('list.length')
    expect(cmsCode).not.toContain('resp.data')
    expect(cmsCode).toContain('nameOf(r)')
    expect(cmsCode).toContain('descOf(r)')
    expect(cmsCode).toContain('r.status')
    expect(cmsCode).toContain('r.createTime')
  })

  it('真实栏目信封注入：真实字段进详情对象，无文档数/首篇伪指标', () => {
    const detail = buildCmsDetail(realColumnRow())
    expect(detail['栏目']).toBe('新闻栏目')
    expect(detail['栏目说明']).toBe('新闻类文档栏目')
    expect(detail['栏目状态']).toBe('已启用')
    expect(detail['创建时间']).toBe('2026-01-01 10:00:00')
    expect(detail).not.toHaveProperty('文档数')
    expect(detail).not.toHaveProperty('首篇')
  })

  it('反证：栏目状态若直出英文原值，正向断言必然变红', () => {
    const row = realColumnRow()
    expect(row.status).toBe('enabled')
    expect(statusLabel(row.status)).not.toBe(row.status)
    expect(buildCmsDetail(row)['栏目状态']).not.toBe(row.status)
  })

  it('空值信封：诚实说明而非假数值/破折号，仍无文档数/首篇', () => {
    const detail = buildCmsDetail({ id: 'col-2', name: '空栏目' })
    expect(String(detail['栏目说明'])).toContain('暂无描述')
    expect(String(detail['栏目说明'])).not.toContain('—')
    expect(detail['栏目状态']).toBe('未设置')
    expect(detail['创建时间']).toBe('未知')
    expect(detail).not.toHaveProperty('文档数')
    expect(detail).not.toHaveProperty('首篇')
  })

  it('详情模板仍按名渲染 detailText：真实字段可达 DOM（非位置拆分）', () => {
    const detailPart = between(P, '<view class="detail-section"', '</template>')
    expect(detailPart).toContain('{{ detailText() }}')
    expect(script).toContain('function detailText(): string {')
    expect(script).toContain('JSON.stringify(detail.value, null, 2)')
    expect(detailPart).not.toContain('parts[0]')
    expect(detailPart).not.toContain('.split(')
  })
})
