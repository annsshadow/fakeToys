// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * OrganizationSelector 选中状态无障碍契约（WCAG 4.1.2 Name, Role, Value）。
 *
 * t840：原文件读 OrganizationSelector.vue 源码、用正则切出 type-button / result-item，
 * 断言模板里写了 :aria-pressed。现在真挂载组件，点真实按钮后断言 aria-pressed 与选中
 * 状态同步；类型切换还断言后续搜索真的用新类型。
 */
import { createApp, defineComponent, h, nextTick, ref } from 'vue'
import { describe, expect, it, vi } from 'vitest'

type Item = { type: 'unit' | 'person' | 'identity'; id: string; name: string }

async function settle(rounds = 20): Promise<void> {
  for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() }
}

async function mountSelector(options: {
  types?: Array<'unit' | 'person' | 'identity'>
  searcher?: (type: string, keyword: string) => Promise<Item[]>
  modelValue?: Item[]
} = {}) {
  const { default: OrganizationSelector } = await import('./OrganizationSelector.vue')
  const selected = ref<Item[]>(options.modelValue ?? [])
  const searcher = vi.fn(options.searcher ?? (async () => []))
  const Wrapper = defineComponent({
    setup() {
      return () => h(OrganizationSelector, {
        modelValue: selected.value,
        types: options.types,
        searcher,
        'onUpdate:modelValue': (value: Item[]) => { selected.value = value },
      })
    },
  })
  const host = document.createElement('div')
  document.body.appendChild(host)
  createApp(Wrapper).mount(host)
  await settle()
  return { host, selected, searcher }
}

async function submitSearch(host: HTMLElement, keyword: string): Promise<void> {
  const input = host.querySelector('.search-input') as HTMLInputElement
  input.value = keyword
  input.dispatchEvent(new Event('input'))
  const form = host.querySelector('form.search-row') as HTMLFormElement
  form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
  await settle()
}

function typeButtons(host: HTMLElement): HTMLButtonElement[] {
  return Array.from(host.querySelectorAll('.type-button')) as HTMLButtonElement[]
}
function resultButtons(host: HTMLElement): HTMLButtonElement[] {
  return Array.from(host.querySelectorAll('.result-item')) as HTMLButtonElement[]
}

describe('OrganizationSelector 选中状态无障碍契约（WCAG 4.1.2 Name, Role, Value）', () => {
  it('切换类型的 type-button 用 aria-pressed 暴露当前激活类型', async () => {
    const { host, searcher } = await mountSelector({ types: ['unit', 'person'] })

    expect(typeButtons(host).map((b) => (b.textContent ?? '').trim())).toEqual(['组织', '人员'])
    expect(typeButtons(host)[0].getAttribute('aria-pressed')).toBe('true')
    expect(typeButtons(host)[1].getAttribute('aria-pressed')).toBe('false')

    typeButtons(host)[1].dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await settle()
    expect(typeButtons(host)[0].getAttribute('aria-pressed')).toBe('false')
    expect(typeButtons(host)[1].getAttribute('aria-pressed')).toBe('true')

    await submitSearch(host, '张三')
    expect(searcher, '切换类型后搜索应使用新类型').toHaveBeenCalledWith('person', '张三')
  })

  it('搜索结果的 result-item 用 aria-pressed 暴露该项是否已选', async () => {
    const first: Item = { type: 'person', id: 'p1', name: '张三' }
    const second: Item = { type: 'person', id: 'p2', name: '李四' }
    const { host } = await mountSelector({
      types: ['person'],
      searcher: async () => [first, second],
    })

    await submitSearch(host, '张')
    expect(resultButtons(host).length).toBe(2)
    expect(resultButtons(host)[0].getAttribute('aria-pressed')).toBe('false')

    resultButtons(host)[0].dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await settle()
    expect(resultButtons(host)[0].getAttribute('aria-pressed')).toBe('true')
    expect(host.querySelectorAll('.selected-item').length).toBe(1)

    resultButtons(host)[0].dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await settle()
    expect(resultButtons(host)[0].getAttribute('aria-pressed')).toBe('false')
    expect(host.querySelectorAll('.selected-item').length).toBe(0)
  })
})
