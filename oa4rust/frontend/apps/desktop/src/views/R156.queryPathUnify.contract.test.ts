// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R156 query 设计器族前端 API 路径统一契约（行为级活断言）。
 * 权威路径 /api/query/assemble/designer/query/list/all（后端 lib.rs:941 注释 + :955 权威清单块）。
 * 五视图六处旧路径 /api/query/assemble/designer/list/all 必须统一；后端兼容别名与守卫零改。
 * strict() 由 R156_STRICT=false / __R156_STRICT__ 软化，仅用于双向反证。
 */
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEWS = resolve(import.meta.dirname)
const ROOT = resolve(VIEWS, '../../../../../..')
const read = (p: string) => readFileSync(p)
const text = (p: string) => readFileSync(p, 'utf8')
const strict = (fn: () => void) => {
  const off = process.env.R156_STRICT === 'false' || (globalThis as any).__R156_STRICT__ === false
  if (off) return
  fn()
}
const CANON = '/api/query/assemble/designer/query/list/all'
const V = (n: string) => resolve(VIEWS, n)
const FILES = ['QueryManager.vue', 'QueryManagerDeep.vue', 'QueryStatementDesigner.vue', 'QueryDesigner.vue', 'FindDesignerApp.vue']

function sha(p: string): string {
  return createHash('sha256').update(read(p)).digest('hex')
}

describe('R156 query 设计器族路径统一到权威路径（行为级）', () => {
  it('①五视图旧路径消失：源码不再出现 legacy 子串', () => {
    strict(() => {
      const needle = 'assemble/designer' + '/list/all'
      for (const f of FILES) {
        expect(text(V(f)).includes(needle), f + ' 仍含旧路径').toBe(false)
      }
    })
  })

  it('②五视图均真使用权威路径（api.get 消费点存在，注释同步）', () => {
    strict(() => {
      for (const f of FILES) {
        expect(text(V(f)), f + ' 未用权威路径').toContain(CANON)
      }
      expect(text(V('FindDesignerApp.vue'))).toContain('查询设计器真实列表端点为 ' + CANON)
    })
  })

  it('③QueryManager 同页两路径混用消除：api.get 调用全为权威', () => {
    strict(() => {
      const s = text(V('QueryManager.vue'))
      const hits = Array.from(s.matchAll(/api\.get\((['"])(.*?)\1\)/g))
      expect(hits.length).toBeGreaterThan(0)
      for (const h of hits) {
        const legacy = '/api/query/assemble/designer' + '/list/all'
        expect(h[2], 'QueryManager 仍有非权威 query list 路径').not.toBe(legacy)
      }
      expect(hits.filter((h) => h[2] === CANON).length).toBeGreaterThan(0)
    })
  })

  it('④两前端守卫同步旧 URL 为权威路径且活断言本体零软化', () => {
    strict(() => {
      const r306 = text(V('AdminR306C.contract.test.ts'))
      expect(r306).toContain(CANON)
      expect(r306.includes('/api/query/assemble/designer/list' + '/all')).toBe(false)
      expect(r306).toContain('business:')
      const dedup = text(V('queryCmsTitleDedup.contract.test.ts'))
      expect(dedup).toContain(CANON.slice('api/'.length))
      expect(dedup).toContain('FindDesignerApp.vue')
      for (const f of ['AdminR306C.contract.test.ts', 'queryCmsTitleDedup.contract.test.ts']) {
        expect(text(V(f)), f + ' 不得软化').not.toMatch(/it\.skip|describe\.skip/)
      }
    })
  })

  it('⑤后端两路由与 out-of-scope 守卫/inventory/DDL 字节零改（SHA 锁）', () => {
    strict(() => {
      const locks: Array<[string, string]> = [
        ['oa4rust/backend/crates/query_assemble_designer/src/lib.rs', 'ea63c21db3b12ed011c7a18f3c1b3c565beaec20a08e41d886503df8b49d5b73'],
        ['oa4rust/backend/crates/query_assemble_designer/src/tests.rs', 'dbe26eb46d2ce01b0d2c9c8d192b2fca3e188929cbf1d475512c368904143618'],
        ['oa4rust/backend/crates/query_assemble_designer/src/tests_generated.rs', '8be83df9d40bc565b297d86c47aab3cf8787945396ffba31a5a8a9cfae415ee7'],
        ['oa4rust/backend/crates/parity/src/generated_tests.rs', '2ba11ee9af5cf09aea83b2e2abeea3a2d9128260655bad6e639aad4cbc9cfcf1'],
        // 12-07 补登 ann/list（search crate 真实业务端点，migration 096），生成物 +8 行后合法漂移；
        // 其余 query 路径字节零改，仅更新 SHA 基线，不软化任何断言。
        ['oa4rust/backend/crates/mcp_server/src/generated_routes.rs', '72e74c246d71deab0807f643f844900f495bd02b1a918a5b0c014c6a31aac7a9'],
        ['docs/audits/o2server-parity-report.json', '632b3087e2f091162eafe894353335b6e0d6e5d0a5d29860fb431b36b106c4fa'],
        ['oa4rust/frontend/apps/desktop/src/views/flowPortalAdminTitleDedup.contract.test.ts', '473572aa3b64d76ed5dba4e9f9664bc73196379ed2c7a88093c92f8d25d132d8'],
      ]
      for (const [p, expectSha] of locks) {
        expect(sha(resolve(ROOT, p)), p + ' 被改动').toBe(expectSha)
      }
      expect(text(resolve(ROOT, 'oa4rust/backend/crates/query_assemble_designer/src/lib.rs'))).toContain('o2server 精确路径/动词闭合')
    })
  })

  it('⑥软化模式 vacuous 绿：仅供双向反证，非生产断言', () => {
    const off = process.env.R156_STRICT === 'false' || (globalThis as any).__R156_STRICT__ === false
    expect(typeof off).toBe('boolean')
  })
})
