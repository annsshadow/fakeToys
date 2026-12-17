// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 列表页两条分页不变量（静态契约）。
 *
 * 1) 删除/移除后的页码回收：运营在末页删掉该页最后一条后，总数变小但页码
 *    不变 → 重拉的是已不存在的 offset，表格空白、分页器却还停在该页。
 *    DefensesView 与 ContentView 各修过一次（`if (rows.length === 1 &&
 *    page > 1) page -= 1` 再重拉）；同类缺陷容易被下一个列表页重新引入。
 *
 * 2) 分页器 total 封顶（R97）：后端拒绝 offset > 25,000。前端不能等 400 再
 *    提示，必须给 el-pagination 喂 cappedTotal(...) 后的 total，让「下一页」
 *    自然禁用。任何一页直接传原始 total 都会重新引入「点到必然被拒的页」。
 *
 * 扫描器本身用修复前/后的片段各验一次（有牙齿、非空转）。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync, readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const viewsDir = join(root, 'src', 'views')
const viewFiles = readdirSync(viewsDir).filter((f) => f.endsWith('.vue'))
const readView = (f: string) => readFileSync(join(viewsDir, f), 'utf8')

interface Handler {
  name: string
  body: string
}

/**
 * 去掉注释再扫描。
 *
 * 只做静态扫描时，**被注释掉的守卫**同样会命中正则 —— 那正是「看起来有守卫、
 * 实际没有」。先把块注释与行注释剥掉（避开 `https://` 里的 `//`），
 * 保证命中的是真正会执行的代码。
 */
function stripComments(src: string): string {
  return src
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/(^|[^:])\/\/[^\n]*/g, '$1')
}

/** 取出源码里所有 `async function name(...) { ... }` 的函数体（按花括号配对）。 */
function asyncFunctions(src: string): Handler[] {
  const code = stripComments(src)
  const out: Handler[] = []
  const re = /async function (\w+)\s*\(/g
  let m: RegExpExecArray | null
  while ((m = re.exec(code))) {
    const start = code.indexOf('{', m.index)
    if (start < 0) continue
    let depth = 0
    let i = start
    for (; i < code.length; i += 1) {
      if (code[i] === '{') depth += 1
      else if (code[i] === '}') {
        depth -= 1
        if (depth === 0) break
      }
    }
    out.push({ name: m[1], body: code.slice(start, i + 1) })
  }
  return out
}

/**
 * 返回「删完就重拉、却没回收页码」的处理函数（`view.vue:handlerName`）。
 *
 * 判据（全部命中才算违规）：
 * - 函数体里有 `await deleteXxx(`（真的删了服务端数据）；
 * - 函数体里有 `await loadXxx(`（会重拉，页码才有意义）；
 * - 缺少 `xxxPage.value > 1` 或 `xxxPage.value -= 1` 任一守卫。
 */
export function unguardedDeleteHandlers(src: string, view: string): string[] {
  return asyncFunctions(src)
    .filter((h) => /await\s+delete\w*\(/i.test(h.body) && /await\s+load\w*\(/.test(h.body))
    .filter((h) => !(/\w*[Pp]age\.value\s*>\s*1/.test(h.body) && /\w*[Pp]age\.value\s*-=\s*1/.test(h.body)))
    .map((h) => `${view}:${h.name}`)
}

/** 每个 `<el-pagination ... />` 上 `:total` 的绑定表达式。 */
export function paginationTotalBindings(src: string): string[] {
  return [...src.matchAll(/<el-pagination[\s\S]*?\/>/g)].map((m) => {
    const t = m[0].match(/:total="([^"]*)"/)
    return t ? t[1] : ''
  })
}

describe('列表页删除后的分页回收契约', () => {
  it('每个「删除成功即重拉」的处理函数都先回收页码', () => {
    const bad = viewFiles.flatMap((f) => unguardedDeleteHandlers(readView(f), f))
    expect(bad, '删除末页最后一条后必须 page.value -= 1 再重拉，否则停在空页').toEqual([])
  })

  it('扫描器非空转：确实覆盖了公告与防线两个删除入口', () => {
    const guarded = viewFiles.flatMap((f) =>
      asyncFunctions(readView(f))
        .filter((h) => /await\s+delete\w*\(/i.test(h.body))
        .map((h) => `${f}:${h.name}`),
    )
    expect(guarded).toContain('ContentView.vue:onDeleteAnn')
    expect(guarded).toContain('DefensesView.vue:onDeleteDefense')
  })

  it('扫描器有牙齿：修复前的写法（删完直接重拉）会被判红', () => {
    const buggy = `
      async function onDeleteAnn(a) {
        await deleteAnnouncement(a.id)
        await loadAll()
      }
    `
    expect(unguardedDeleteHandlers(buggy, 'Fixture.vue')).toEqual(['Fixture.vue:onDeleteAnn'])

    const fixed = `
      async function onDeleteAnn(a) {
        await deleteAnnouncement(a.id)
        if (announcements.value.length === 1 && annPage.value > 1) annPage.value -= 1
        await loadAll()
      }
    `
    expect(unguardedDeleteHandlers(fixed, 'Fixture.vue')).toEqual([])
  })
})

describe('分页器 total 封顶契约（R97）', () => {
  it('每个 el-pagination 的 total 都经过 cappedTotal 封顶', () => {
    const bad = viewFiles.flatMap((f) =>
      paginationTotalBindings(readView(f))
        .filter((t) => !/^cappedTotal\(/.test(t))
        .map((t) => `${f}: :total="${t}"`),
    )
    expect(bad, '原始 total 会让用户翻到 offset>25000 的页并被后端 400 拒绝').toEqual([])
  })

  it('扫描器非空转：至少覆盖 9 个分页器', () => {
    const n = viewFiles.reduce((acc, f) => acc + paginationTotalBindings(readView(f)).length, 0)
    expect(n).toBeGreaterThanOrEqual(9)
  })

  it('扫描器有牙齿：未封顶的绑定会被判红', () => {
    const raw = '<el-pagination :total="total" :page-size="50" />'
    const capped = '<el-pagination :total="cappedTotal(total, 50)" :page-size="50" />'
    expect(paginationTotalBindings(raw)).toEqual(['total'])
    expect(paginationTotalBindings(capped)).toEqual(['cappedTotal(total, 50)'])
  })
})
