// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = dirname(fileURLToPath(import.meta.url))
const src = (): string => readFileSync(resolve(here, 'ControlPanelApp.vue'), 'utf8')

// 与 AdminZone.aiStyle.B5 同构的深度计数截取，兼容 <template #actions> 嵌套。
function tpl(s: string): string {
  const start = s.indexOf('<template>')
  let depth = 0
  for (let i = start; i < s.length; i++) {
    if (s.startsWith('<template', i) && !s.startsWith('</template', i)) depth++
    if (s.startsWith('</template>', i)) {
      depth--
      if (depth === 0) return s.slice(start, i + '</template>'.length)
    }
  }
  return s.slice(start)
}

function between(text: string, from: string, to: string): string {
  const a = text.indexOf(from)
  const b = text.indexOf(to, a + from.length)
  if (a < 0 || b < 0) return ''
  return text.slice(a, b)
}

function openTagNear(html: string, labelIndex: number): string {
  const open = html.lastIndexOf('<section', labelIndex)
  const end = html.indexOf('>', labelIndex)
  return open < 0 || end < 0 ? '' : html.slice(open, end + 1)
}

describe('R19 系统概览三分区 IA（概览统计 → 设计器中心 → 最近应用）', () => {
  it('三个 role=region + aria-label 分区按任务顺序出现且开标签完整', () => {
    const html = tpl(src())
    const a = html.indexOf('aria-label="概览统计"')
    const b = html.indexOf('aria-label="设计器中心"')
    const c = html.indexOf('aria-label="最近应用"')
    expect(a, '概览统计分区缺失').toBeGreaterThan(-1)
    expect(b, '设计器中心分区缺失').toBeGreaterThan(a)
    expect(c, '最近应用分区缺失').toBeGreaterThan(b)
    for (const [name, at] of [['概览统计', a], ['设计器中心', b], ['最近应用', c]] as const) {
      const tag = openTagNear(html, at)
      expect(tag, name + ' section 开标签缺失').not.toBe('')
      expect(tag, name + ' 缺 role=region').toContain('role="region"')
      expect(tag, name + ' 缺 aria-label').toContain('aria-label="' + name + '"')
    }
  })

  it('概览统计区真消费 stats 四卡与 loadStats 刷新按钮（非死控件）', () => {
    const secA = between(tpl(src()), 'aria-label="概览统计"', 'aria-label="设计器中心"')
    expect(secA, '概览统计分区切片为空').not.toBe('')
    expect(secA).toContain('<AdminPageHeader')
    expect(secA).toContain('@click="loadStats"')
    expect(secA).toContain('<div class="stats-row glass-card ai-page-b5">')
    expect(secA).toContain('v-for="s in stats"')
    expect(secA).toContain('stat-card')
    expect(secA).toContain('{{ s.value }}')
    expect(secA).toContain('{{ s.label }}')
  })

  it('设计器中心区 designers 八卡 router-link 真跳转且全部保持 /app/admin/* 原路径', () => {
    const s = src()
    const secB = between(tpl(s), 'aria-label="设计器中心"', 'aria-label="最近应用"')
    expect(secB, '设计器中心分区切片为空').not.toBe('')
    expect(secB).toContain('v-for="item in designers"')
    expect(secB).toContain(':to="item.path"')
    expect(secB).toContain('{{ item.icon }}')
    expect(secB).toContain('{{ item.title }}')
    expect(secB).toContain('{{ item.desc }}')
    expect(secB).toContain('nav-card')
    const adminPaths = s.split("path: '/app/admin/").length - 1
    const allPaths = s.split("path: '/app/").length - 1
    expect(adminPaths, 'designers 八卡应保持 8 条 /app/admin 路径').toBe(8)
    expect(allPaths, '不得残留非 admin 的 /app/* 旧路径').toBe(8)
  })

  it('最近应用区 apps.slice(0,6) 列表真渲染且 router-link 保持 /app/admin/program', () => {
    const s = src()
    const t = tpl(s)
    const secC = t.slice(t.indexOf('aria-label="最近应用"'))
    expect(secC, '最近应用分区切片为空').not.toBe('')
    expect(secC).toContain('v-if="apps.length > 0"')
    expect(secC).toContain('apps.slice(0,6)')
    expect(secC).toContain("'/app/admin/program'")
    expect(secC).toContain('{{ a.name }}')
    expect(secC).toContain('{{ a.flag }}')
    expect(secC).not.toContain("to='/app/program'")
  })

  it('script 关键逻辑逐字保留（imports/stats/apps/designers/loadStats/onMounted），无位置拆分', () => {
    const s = src()
    const script = s.slice(s.indexOf('<script setup lang="ts">'), s.indexOf('</script>'))
    const anchors = [
      "import { api } from '@oa4rust/sdk'",
      "import { onMounted, ref } from 'vue'",
      "import { AdminPageHeader } from '../components/admin'",
      'const stats = ref([',
      'const apps = ref<Array<{ id: string; name: string; flag: string }>>([])',
      'const designers = [',
      'async function loadStats()',
      'Promise.allSettled([',
      "api.get('/api/processplatform/assemble/surface/work/count/currentperson')",
      "api.get('/api/program_center/application/list')",
      'stats.value = [',
      'apps.value = list.map(',
      'onMounted(loadStats)',
    ]
    for (const anchor of anchors) expect(script, 'script 锚点丢失: ' + anchor).toContain(anchor)
    expect(script, '禁止位置拆分取值').not.toContain('parts[0]')
    expect(script, '禁止位置拆分取值').not.toContain('row[0]')
  })

  it('守卫锚点全保留：AdminPageHeader/stat-card/nav-view ai-page-b5/AI 令牌样式段不动', () => {
    const s = src()
    const html = tpl(s)
    expect(s).toContain('AdminPageHeader')
    expect(s).toContain('stat-card')
    expect(html).toContain('class="nav-view ai-page-b5"')
    expect(html).toContain('data-testid="control-panel-page"')
    expect(html).toContain('ai-gradient-text')
    expect(html).toContain('b5-title')
    expect(html).toContain('glass-card')
    expect(s).toContain('.ai-page-b5.ai-page-b5, .ai-page-b5 .ai-page-b5 {')
    expect(s).toContain('background: var(--ai-gradient-surface);')
    expect(s).toContain('border: 1px solid var(--ai-glass-border)')
    expect(s).toContain('box-shadow: var(--ai-shadow-2)')
  })
})
