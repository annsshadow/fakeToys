// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R225 动态表单必填语义（WCAG 3.3.2 / 4.1.2）行为断言。
 *
 * t705：由源码字符串断言改为 jsdom 真挂载（createApp + mount）。断言的是
 * 渲染结果而不是模板文本：必填控件暴露原生 required / aria-required，可选
 * 控件不渲染 required="false"，多选组用 role=group + aria-required 表达必填，
 * 装饰性星号对读屏隐藏。源码锚点类断言已由「每种 kind 都真实渲染出对应
 * 控件」覆盖：若模板分支被删，下面的 DOM 查询会直接查不到元素。
 */
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, h, type App } from 'vue'
import XformRuntime from './XformRuntime.vue'
import type { FormMode, FormValue, XformDefinition, XformLayout, XformModule } from '../contracts/xform'

function definition(modules: XformModule[]): XformDefinition {
  const moduleList = Object.fromEntries(modules.map((module) => [module.id, module]))
  const root = modules.map((module) => module.id)
  const layout = (mode: FormMode): XformLayout => ({ mode, root, domTree: [], columns: 1, gutter: 16 })
  return {
    $version: '1',
    name: 'required-a11y',
    application: 'oa4rust',
    moduleList,
    layouts: { desktop: layout('desktop'), mobile: layout('mobile') },
    actions: {},
    events: {},
    validation: {},
  }
}

const H = {
  apps: [] as App[],
  host: null as HTMLDivElement | null,
}

function render(def: XformDefinition, modelValue: Record<string, FormValue> = {}): HTMLDivElement {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp({ render: () => h(XformRuntime, { definition: def, modelValue }) })
  app.mount(host)
  H.apps.push(app)
  H.host = host
  return host
}

afterEach(() => {
  for (const app of H.apps.splice(0)) app.unmount()
  H.host = null
  document.body.innerHTML = ''
})

describe('XformRuntime required-field semantics (R225 / WCAG 3.3.2, 4.1.2)', () => {
  it('renders one control per module kind', () => {
    render(
      definition([
        { id: 'm-text', name: 'title', label: '标题', type: 'Textfield' },
        { id: 'm-area', name: 'desc', label: '描述', type: 'Textarea' },
        { id: 'm-select', name: 'cat', label: '类别', type: 'Select', options: [{ value: 'a', label: 'A' }] },
        { id: 'm-check', name: 'tags', label: '标签', type: 'CheckboxGroup', options: [{ value: 'x', label: 'X' }] },
        { id: 'm-number', name: 'amount', label: '金额', type: 'Numberfield' },
        { id: 'm-label', name: 'hint', label: '说明', type: 'Label' },
      ]),
    )
    expect(document.querySelector('textarea')).not.toBeNull()
    expect(document.querySelector('select')).not.toBeNull()
    expect(document.querySelector('.xform-options[role="group"]')).not.toBeNull()
    expect(document.querySelector('input[type="number"]')).not.toBeNull()
    expect(document.querySelector('.xform-display')?.textContent).toContain('说明')
  })

  it('hides the decorative asterisk from screen readers', () => {
    render(
      definition([
        { id: 'm-text', name: 'title', label: '标题', type: 'Textfield', required: true },
        { id: 'm-memo', name: 'memo', label: '备注', type: 'Textfield' },
      ]),
    )
    const stars = Array.from(document.querySelectorAll('span.required'))
    expect(stars).toHaveLength(1)
    for (const star of stars) expect(star.getAttribute('aria-hidden')).toBe('true')
  })

  it('drives textarea required state from module.required', () => {
    render(
      definition([
        { id: 'm-area', name: 'desc', label: '描述', type: 'Textarea', required: true },
        { id: 'm-note', name: 'note', label: '备注', type: 'Textarea' },
      ]),
    )
    const [required, optional] = Array.from(document.querySelectorAll('textarea'))
    expect(required.required).toBe(true)
    expect(optional.hasAttribute('required')).toBe(false)
  })

  it('drives select required state from module.required', () => {
    render(
      definition([
        { id: 'm-select', name: 'cat', label: '类别', type: 'Select', required: true, options: [{ value: 'a', label: 'A' }] },
        { id: 'm-kind', name: 'kind', label: '种类', type: 'Select', options: [{ value: 'b', label: 'B' }] },
      ]),
    )
    const [required, optional] = Array.from(document.querySelectorAll('select'))
    expect(required.required).toBe(true)
    expect(optional.hasAttribute('required')).toBe(false)
  })

  it('drives plain input required state from module.required', () => {
    render(
      definition([
        { id: 'm-text', name: 'title', label: '标题', type: 'Textfield', required: true },
        { id: 'm-memo', name: 'memo', label: '备注', type: 'Textfield' },
      ]),
    )
    const inputs = Array.from(document.querySelectorAll<HTMLInputElement>('input[type="text"]'))
    const required = inputs.find((input) => input.id === 'm-text')
    const optional = inputs.find((input) => input.id === 'm-memo')
    expect(required?.required).toBe(true)
    expect(optional?.hasAttribute('required')).toBe(false)
  })

  it('expresses a required checkbox group via role=group + aria-required', () => {
    render(
      definition([
        { id: 'm-check', name: 'tags', label: '标签', type: 'CheckboxGroup', required: true, options: [{ value: 'x', label: 'X' }] },
        { id: 'm-opt', name: 'flags', label: '标记', type: 'CheckboxGroup', options: [{ value: 'y', label: 'Y' }] },
      ]),
    )
    const [required, optional] = Array.from(document.querySelectorAll('[role="group"]'))
    expect(required.getAttribute('aria-required')).toBe('true')
    expect(optional.hasAttribute('aria-required')).toBe(false)
  })
})
