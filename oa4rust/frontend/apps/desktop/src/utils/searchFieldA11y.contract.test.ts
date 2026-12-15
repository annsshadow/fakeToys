// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R217/R235 搜索框可访问名称增强器的契约测试（WCAG 4.1.2 / 3.3.2）。
 * 全部通过真实 jsdom DOM 行为断言：无名称的输入框用 placeholder 补出 aria-label，
 * 已有任何形式名称一律尊重，卸载还原我们注入的属性。
 */
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { installSearchFieldA11y } from './searchFieldA11y'

const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0))

let dispose: () => void = () => {}

function inputWithClass(className: string, placeholder = '搜索标题 / 分类...'): HTMLInputElement {
  const input = document.createElement('input')
  input.className = className
  if (placeholder) input.setAttribute('placeholder', placeholder)
  document.body.appendChild(input)
  return input
}

beforeEach(() => {
  document.body.innerHTML = ''
})

afterEach(() => {
  dispose()
  dispose = () => {}
  document.body.innerHTML = ''
})

describe('搜索框 aria-label 自动增强', () => {
  it('无名称输入框用 placeholder 补出 aria-label', async () => {
    const input = inputWithClass('search-input', '  搜索关键字  ')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    // placeholder 被 trim 后作为可访问名称。
    expect(input.getAttribute('aria-label')).toBe('搜索关键字')
  })

  it('覆盖 R235 列举的全部 9 种搜索/筛选 class', async () => {
    const classes = [
      'search-input',
      'search-input-lg',
      'search',
      'sb-input',
      'qs-input',
      'ra-filter',
      'result-filter',
      'list-input',
      'fi2',
    ]
    const inputs = classes.map((c) => inputWithClass(c, `ph-${c}`))
    dispose = installSearchFieldA11y(document.body)
    await flush()
    for (const input of inputs) {
      expect(input.getAttribute('aria-label')).toBe(input.getAttribute('placeholder'))
    }
  })

  it('非搜索类输入框（如 .tmp-input）不注入', async () => {
    const input = inputWithClass('tmp-input', '备注内容...')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.hasAttribute('aria-label')).toBe(false)
  })

  it('已有 aria-label 的输入框不被覆盖', async () => {
    const input = inputWithClass('search-input')
    input.setAttribute('aria-label', '已有名称')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.getAttribute('aria-label')).toBe('已有名称')
  })

  it('已有 aria-labelledby 的输入框不被覆盖', async () => {
    const input = inputWithClass('search-input')
    input.setAttribute('aria-labelledby', 'external-label')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.hasAttribute('aria-label')).toBe(false)
  })

  it('已有非空 title 的输入框不被覆盖', async () => {
    const input = inputWithClass('search-input')
    input.title = '标题提示'
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.hasAttribute('aria-label')).toBe(false)
  })

  it('空白 title 不作为名称，仍从 placeholder 注入', async () => {
    const input = inputWithClass('search-input', '真实占位')
    input.title = '   '
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.getAttribute('aria-label')).toBe('真实占位')
  })

  it('通过 label[for] 关联的输入框不被覆盖', async () => {
    const input = inputWithClass('search-input')
    input.id = 'named-by-label'
    const label = document.createElement('label')
    label.setAttribute('for', 'named-by-label')
    label.textContent = '标题'
    document.body.appendChild(label)
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.hasAttribute('aria-label')).toBe(false)
  })

  it('包裹式 label 的输入框不被覆盖', async () => {
    const wrap = document.createElement('label')
    const input = document.createElement('input')
    input.className = 'search-input'
    input.setAttribute('placeholder', '搜索')
    wrap.appendChild(input)
    document.body.appendChild(wrap)
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.hasAttribute('aria-label')).toBe(false)
  })

  it('id 存在但无匹配 label 时仍从 placeholder 注入', async () => {
    const input = inputWithClass('search-input', '搜索-X')
    input.id = 'orphan-id'
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.getAttribute('aria-label')).toBe('搜索-X')
  })

  it('无 placeholder 的输入框不注入', async () => {
    const input = inputWithClass('search-input', '')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.hasAttribute('aria-label')).toBe(false)
  })

  it('纯空白 placeholder 不注入', async () => {
    const input = inputWithClass('search-input', '   ')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.hasAttribute('aria-label')).toBe(false)
  })

  it('MutationObserver 处理安装后动态出现的输入框', async () => {
    dispose = installSearchFieldA11y(document.body)
    await flush()
    const late = inputWithClass('search-input', '后出现')
    await flush()
    expect(late.getAttribute('aria-label')).toBe('后出现')
  })

  it('placeholder 属性变化触发重新处理（尚未有名称时）', async () => {
    const input = inputWithClass('search-input', '')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.hasAttribute('aria-label')).toBe(false)
    input.setAttribute('placeholder', '后来补充')
    await flush()
    expect(input.getAttribute('aria-label')).toBe('后来补充')
  })

  it('已注入名称后不再因 placeholder 变化被改写', async () => {
    const input = inputWithClass('search-input', '首次')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.getAttribute('aria-label')).toBe('首次')
    input.setAttribute('placeholder', '二次')
    await flush()
    // seen 记忆保证不重写已注入元素。
    expect(input.getAttribute('aria-label')).toBe('首次')
  })

  it('卸载后还原注入的 aria-label，且重复卸载幂等', async () => {
    const input = inputWithClass('search-input', '待还原')
    dispose = installSearchFieldA11y(document.body)
    await flush()
    expect(input.getAttribute('aria-label')).toBe('待还原')
    dispose()
    expect(input.hasAttribute('aria-label')).toBe(false)
    expect(() => dispose()).not.toThrow()
  })

  it('卸载后新出现的输入框不再被处理', async () => {
    dispose = installSearchFieldA11y(document.body)
    await flush()
    dispose()
    const late = inputWithClass('search-input', '卸载后')
    await flush()
    expect(late.hasAttribute('aria-label')).toBe(false)
  })
})
