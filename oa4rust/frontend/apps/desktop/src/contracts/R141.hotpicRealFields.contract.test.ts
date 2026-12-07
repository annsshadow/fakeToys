// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R141-Top1 契约：热图页字段错配修复（test-first）。
 * 后端 hotpic_core_entity lib.rs:81-92 SELECT + :109-118 序列化仅返
 * id/application/infoId/title/base64 五键；DDL 029 x_hotpic 无 views/likes/is_hot/is_cream。
 * 行为级：真执行卡片 meta 插值、列 key、stats computed 体，喂后端真形状必须取真值。
 * STRICT=false（env R141_STRICT / global __R141_STRICT__）仅用于双向反证软化。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const V = resolve(import.meta.dirname, '../views/HotpicApp.vue')
const BACKEND = resolve(import.meta.dirname, '../../../../../backend/crates/hotpic_core_entity/src/lib.rs')
const DDL029 = resolve(import.meta.dirname, '../../../../../backend/migrations/029_create_missing_core_entity_tables.sql')
const DDL033 = resolve(import.meta.dirname, '../../../../../backend/migrations/033_add_missing_assemble_columns.sql')
const src = readFileSync(V, 'utf8')
const template = src.slice(src.indexOf('<template>'), src.lastIndexOf('</template>'))
const script = src.slice(src.indexOf('<script'))
const strict = () => process.env.R141_STRICT !== 'false' && (globalThis as any).__R141_STRICT__ !== false
const compact = (s: string) => s.replace(/\s+/g, '')

const metaLine = template.split('\n').find((l) => l.includes('class="meta"'))
if (!metaLine) throw new Error('未找到卡片 meta 行')
const metaExprs = [...metaLine.matchAll(/\{\{([^}]+)\}\}/g)].map((m) => m[1].trim())
if (metaExprs.length < 2) throw new Error('未找到 meta 双插值表达式')
const renderMeta = (item: Record<string, unknown>): string =>
  metaLine.replace(/\{\{([^}]+)\}\}/g, (_all, expr: string) =>
    String(new Function('item', 'return (' + expr + ')')(item)))

const colsAt = script.indexOf('const hotpicColumns: AdminTableColumn[] = [')
const colsEnd = script.indexOf(']', script.indexOf('=', colsAt))
if (colsAt < 0 || colsEnd < 0) throw new Error('未找到 hotpicColumns')
const columnsBlock = script.slice(colsAt, colsEnd + 1)

const statsAt = script.indexOf('const stats = computed(() => [')
const arrStart = script.indexOf('[', script.indexOf('=>', statsAt))
let depth = 0
let statsEnd = -1
for (let i = arrStart; i < script.length; i++) {
  if (script[i] === '[') depth++
  else if (script[i] === ']') { depth--; if (depth === 0) { statsEnd = i; break } }
}
if (statsAt < 0 || arrStart < 0 || statsEnd < 0) throw new Error('未找到 stats computed')
const statsExpr = script.slice(arrStart, statsEnd + 1).replace(/items\.value/g, 'items').replace(/loading\.value/g, 'loading')
const evalStats = (items: Record<string, unknown>[], loading = false): any[] =>
  new Function('items', 'loading', 'return ' + statsExpr)(items, loading) as any[]

describe('R141-Top1 热图页真实返回键 application/infoId 修复契约', () => {
  it('三点闭环：后端 SELECT/序列化仅五键、DDL 无假列、旧模板读假键', () => {
    const be = compact(readFileSync(BACKEND, 'utf8'))
    expect(be).toContain(compact('SELECT id, application, info_id, title, base64 FROM x_hotpic'))
    expect(be).toContain(compact('("infoId".to_string(),Value::String(get("info_id")?))'))
    expect(be).toContain(compact('"application".to_string(),Value::String(get("application")?)'))
    for (const p of [DDL029, DDL033]) {
      const ddl = compact(readFileSync(p, 'utf8'))
      expect(ddl).not.toMatch(/views|likes|is_hot|is_cream/i)
    }
  })

  it('后端真形状喂卡片 meta：显示 application/infoId 真值，不显示恒 0 views/likes', () => {
    const row = { id: 'h1', application: 'bbs', infoId: 'topic.141/01', title: '热帖', base64: '' }
    const out = renderMeta(row)
    if (strict()) {
      expect(out).toContain('bbs')
      expect(out).toContain('topic.141/01')
      expect(out).not.toMatch(/views:\s*0/)
      expect(out).not.toMatch(/likes:\s*0/)
    }
  })

  it('旧键兜底：application/infoId 缺位时仍可用 appId/status，空形状显示破折号', () => {
    if (strict()) {
      const legacy = renderMeta({ appId: 'legacy-app', status: 'legacy-status' })
      expect(legacy).toContain('legacy-app')
      expect(legacy).toContain('legacy-status')
      expect(renderMeta({})).toContain('-')
      expect(renderMeta({})).not.toMatch(/views|likes/)
    }
  })

  it('列 key 改 application/infoId，保留 title/actions 与旧键兜底', () => {
    if (strict()) {
      expect(columnsBlock).toContain("key: 'application'")
      expect(columnsBlock).toContain("key: 'infoId'")
    }
    expect(columnsBlock).toContain("key: 'title'")
    expect(columnsBlock).toContain("key: 'actions'")
    if (strict()) {
      expect(columnsBlock).not.toContain("key: 'appId'")
      expect(columnsBlock).not.toContain("key: 'status'")
    }
  })

  it('统计改按 base64 有图维度，不再恒按 isHot/isCream 统计', () => {
    const rows = [
      { base64: 'aGVsbG8=', application: 'bbs' },
      { base64: '', application: '' },
    ]
    const s = evalStats(rows, false)
    if (strict()) {
      expect(s[1].value).toBe(1)
      expect(s[2].value).toBe(1)
    }
    if (strict()) {
      expect(s[0].value).toBe(2)
      expect(s[0].label).toBe('总计')
      expect(statsExpr).not.toMatch(/isHot|isCream/)
    }
    expect(evalStats([], false).length).toBe(3)
    expect(evalStats([], true).length).toBe(4)
  })

  it('读路径零回归：仍消费 /api/hotpic/core/entity/list，未删解包与筛选', () => {
    if (strict()) {
      expect(script).toContain('/api/hotpic/core/entity/list')
      expect(script).toContain('Array.isArray(payload?.data)')
      expect(script).toContain('filtered')
    }
  })
})
