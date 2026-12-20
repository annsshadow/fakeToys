// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R119 文件空间「更新时间」列恒—修复契约（test-first）。
 * 后端 file_assemble_control list_files (lib.rs:280) SELECT 未取 x_file.update_time、
 * 序列化 :303-337 未输出 updateTime；前端 ContentFilesView.vue:121
 * String(f.updateTime ?? f.uploadTime ?? '—') 两 key 落空→恒—。
 *
 * t673：前端那一半从「源码取函数体再 new Function」改成**挂载真视图**断言渲染结果；
 * 后端 SELECT/序列化/DDL/路由仍是 Rust/SQL 源码，前端 vitest 里执行不了 ⇒ 保留文本判据
 * 并写明理由（见各用例标题）。模板哈希只断言「是个 64 位十六进制」= fixture 自证，
 * 已被挂载断言覆盖，删除。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const ROOT = resolve(import.meta.dirname, '../../../../../backend')
const LIB = resolve(ROOT, 'crates/file_assemble_control/src/lib.rs')
const ROUTES = resolve(ROOT, 'crates/file_assemble_control/src/routes.rs')
const DDL = resolve(ROOT, 'migrations/032_create_assemble_control_tables.sql')

const lib = () => readFileSync(LIB, 'utf8')
const compact = (s: string) => s.replace(/\s+/g, '')

const H = vi.hoisted(() => ({
  files: [] as Array<Record<string, unknown>>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.startsWith('/file/folder/list')) {
        return Promise.resolve({ type: 'success', data: [{ id: '0', name: '根目录' }] })
      }
      if (path.startsWith('/file/assemble/control/file/list')) {
        return Promise.resolve({ type: 'success', data: { data: H.files, total: H.files.length } })
      }
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
  },
  useSession: () => ({ state: { user: null } }),
  extractErrorMessage: (e: unknown) => String((e as Error)?.message ?? e),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      if (opts.enabled && opts.enabled.value === false) return
      isLoading.value = true
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useQueryClient: () => ({ invalidateQueries: async () => {} }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountView() {
  const { default: View } = await import('../views/ContentFilesView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await settle()
  return { host, app }
}

beforeEach(() => {
  H.files = []
  document.body.innerHTML = ''
})

function listFilesBody(): string {
  const src = lib()
  const s = src.indexOf('pub async fn list_files(')
  expect(s, 'handler list_files 须可定位').toBeGreaterThanOrEqual(0)
  const e = src.indexOf('#[axum::debug_handler]', s + 10)
  return src.slice(s, e > 0 ? e : undefined)
}
const SELECT_NEEDLE = compact('creator,create_time,update_time,folder_id')
const UPDATE_PAIR =
  '("updateTime".to_string(),Value::String(row.get::<_,Option<String>>("update_time").unwrap_or_default(),),),'

describe('R119 文件空间更新时间列字段错配修复', () => {
  it('后端真列交叉核对：DDL x_file 有 update_time 真列（保留：SQL 源码，前端跑不了）', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS "x_file" (')
    expect(s, 'DDL 缺 x_file 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL 缺 update_time 真列').toMatch(/"update_time"\s+TEXT/)
    expect(table, 'create_time 真列须保留').toMatch(/"create_time"\s+TEXT/)
  })

  it('后端 list_files SELECT 真列且序列化输出 updateTime（保留：Rust 源码判据）', () => {
    const h = compact(listFilesBody())
    expect(h, 'SELECT 须包含 update_time 真列').toContain(SELECT_NEEDLE)
    expect(h, '序列化须输出 updateTime 键').toContain(UPDATE_PAIR)
    expect(h, 'createTime 映射须保留（零业务逻辑改动）').toContain(compact('"createTime".to_string()'))
    expect(h, 'folderId 映射须保留').toContain(compact('"folderId".to_string()'))
  })

  it('前端真渲染 UPDATE_TIME：挂载视图断言单元格文本（旧代码两 key 落空恒—）', async () => {
    H.files = [
      { id: 'f1', name: 'a.json', updateTime: '2026-12-03 09:20:00' },
      { id: 'f2', name: 'b.json', uploadTime: '2026-12-02 08:00:00' },
      { id: 'f3', name: 'c.json' },
    ]
    const { host, app } = await mountView()
    try {
      const rows = Array.from(host.querySelectorAll('[data-testid="content-file-row"]'))
      expect(rows).toHaveLength(3)
      expect(host.textContent).toContain('更新时间')
      expect(rows[0].textContent, 'updateTime 须渲成分钟级').toContain('2026-12-03 09:20')
      expect(rows[1].textContent, 'uploadTime 兼容').toContain('2026-12-02 08:00')
      expect(rows[2].textContent, '缺字段须显示「—」').toContain('—')
      // 预览抽屉是交互行为，不是源码里的一句 testid
      rows[0].dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await settle(20)
      expect(host.querySelector('[data-testid="content-file-preview"]'), '点行应打开预览').not.toBeNull()
    } finally {
      app.unmount()
    }
  })

  it('双向反证：后端两处软化断言必须失守（保留：与上一条同属 Rust 源码）', () => {
    const h = compact(listFilesBody())
    const hm1 = h.replace(SELECT_NEEDLE, compact('creator,create_time,folder_id'))
    expect(hm1, 'CAS1 须命中 SELECT 注入点').not.toBe(h)
    expect(hm1.includes(SELECT_NEEDLE), 'CAS1 删列后须失守').toBe(false)
    const hm2 = h.replace(UPDATE_PAIR, '')
    expect(hm2, 'CAS2 须命中序列化注入点').not.toBe(h)
    expect(hm2.includes(UPDATE_PAIR), 'CAS2 删键后须失守').toBe(false)
    const hm3 = h.replace('"updateTime".to_string()', '"updatedAt".to_string()')
    expect(hm3, 'CAS3 须命中键名注入点').not.toBe(h)
    expect(hm3.includes(UPDATE_PAIR), 'CAS3 漂移后须失守').toBe(false)
  })

  it('路由 GET 注册零回归（保留：Rust 路由表源码）', () => {
    expect(readFileSync(ROUTES, 'utf8')).toContain(
      '.route("/file/assemble/control/file/list/{id}", get(list_files))',
    )
  })
})
