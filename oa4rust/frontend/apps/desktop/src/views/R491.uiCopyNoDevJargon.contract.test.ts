// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R491 用户可见文案守卫：产品界面不得暴露后端实现细节（路由路径、HTTP 方法、Rust 文件名、字段列名、ActionResult 术语）。
 * 口径：只扫 template 的文本节点（去掉 {{ 插值 }}、HTML 注释与标签属性），外加点名的人工清单（开发自证语气）；
 * 代码注释与表达式不在扫描范围，避免误伤。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VDIR = import.meta.dirname
function source(file: string): string {
  return readFileSync(resolve(VDIR, file), 'utf8')
}

/** 取 <template>…</template>（平衡计数，容忍内层 <template #xxx>），再去注释、{{…}} 与标签，只留文本。 */
function templateText(file: string): string {
  const src = source(file)
  const tokens = /<template[\s>]|<\/template>/g
  let depth = 0
  let start = -1
  let end = -1
  for (let m = tokens.exec(src); m; m = tokens.exec(src)) {
    if (m[0].startsWith('</')) {
      depth -= 1
      if (depth === 0) {
        end = m.index + m[0].length
        break
      }
    } else {
      if (depth === 0) start = m.index
      depth += 1
    }
  }
  const tpl = start >= 0 && end > start ? src.slice(start, end) : ''
  return tpl
    .replace(/<!--[\s\S]*?-->/g, ' ')
    .replace(/\{\{[\s\S]*?\}\}/g, ' ')
    .replace(/<[^>"']*(?:(?:"[^"]*"|'[^']*')[^>"']*)*>/g, ' ')
}

const VIEWS = [
  'MyTeamView.vue',
  'AccountManagementView.vue',
  'JPushApp.vue',
  'ContentDetailView.vue',
  'MessageCenterView.vue',
  'WorkbenchToday.vue',
  'ApprovalDoneView.vue',
  'ContentReviewView.vue',
  'AttendanceApp.vue',
]

describe('R491 用户可见文案不暴露后端实现细节', () => {
  it.each(VIEWS)('%s 模板文本无 HTTP 方法+路径、源文件名、内部类型或列名', (page) => {
    const text = templateText(page)
    expect(text.trim(), '模板文本不应为空（提取失败会让守卫空转）').not.toBe('')
    expect(text, '出现 HTTP 方法 + 路由路径').not.toMatch(/\b(?:GET|POST|PUT|DELETE|PATCH)\s+\//)
    expect(text, '出现 Rust 源文件名').not.toContain('u2_router')
    expect(text, '出现 ActionResult 术语').not.toContain('ActionResult')
    expect(text, '出现数据库列名或表名').not.toMatch(/leader_id|team_name|unitId|x_org_person\.id/)
  })

  it('人工清单：开发自证语气不出现在用户可见文案里', () => {
    expect(templateText('ContentReviewView.vue'), '模板里仍有落库/入参/服务端/不伪造').not.toMatch(/落库|入参|服务端未|不伪造/)
    const src = source('ContentReviewView.vue')
    expect(src, '成功提示仍有（已落库）').not.toContain('（已落库）')
    expect(src, '成功提示应为（已提交）').toContain('（已提交）')
  })

  it('正向：诚实的缺口说明仍在（数据源字样与办理结果说明不被一起删掉）', () => {
    // t793：改断言**用户可见的模板文本**而不是任意源码位置（更强：脚本/注释里的同名字样不再能骗绿），
    // 同时天然不受格式化/import 重排影响（templateText 已剥标签、注释与插值）。
    expect(templateText('AccountManagementView.vue'), 'R41 要求保留「数据源」').toContain('数据源')
    expect(templateText('ApprovalDoneView.vue'), 'R16 要求保留办理结果缺口说明').toMatch(/办理结果按服务端返回展示/)
    expect(templateText('ContentDetailView.vue'), '详情页须保留域差异的诚实说明').toContain('请以审核列表为准')
  })
})
