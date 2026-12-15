// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { FIELD_ERROR_MARKER, installFormErrorA11y } from './formErrorA11y'

async function flush() {
  await new Promise((resolve) => setTimeout(resolve, 0))
}

let dispose: () => void = () => {}

beforeEach(() => {
  document.body.innerHTML = ''
})
afterEach(() => {
  dispose()
  document.body.innerHTML = ''
})

describe('formErrorA11y 补充：属性恢复与多控件 label 关联', () => {
  it('错误移除后恢复控件原有 aria-invalid/aria-describedby 值（非 null 分支）', async () => {
    const wrap = document.createElement('div')
    wrap.innerHTML = `
      <input id="f1" aria-invalid="grammar" aria-describedby="hint1 hint2" />
      <p ${FIELD_ERROR_MARKER}>错误</p>
    `
    document.body.appendChild(wrap)
    dispose = installFormErrorA11y(document.body)
    await flush()
    const input = wrap.querySelector('input')!
    expect(input.getAttribute('aria-invalid')).toBe('true')
    expect(input.getAttribute('aria-describedby') || '').toContain('hint1 hint2')

    wrap.querySelector('p')!.remove()
    await flush()
    expect(input.getAttribute('aria-invalid')).toBe('grammar')
    expect(input.getAttribute('aria-describedby')).toBe('hint1 hint2')
  })

  it('字段容器含多个控件时，仅 label[for] 指明的控件获得错误关联', async () => {
    const wrap = document.createElement('div')
    wrap.innerHTML = `
      <label for="target">目标</label>
      <input id="other" />
      <input id="target" />
      <p ${FIELD_ERROR_MARKER}>目标字段错误</p>
    `
    document.body.appendChild(wrap)
    dispose = installFormErrorA11y(document.body)
    await flush()
    const target = wrap.querySelector('#target')!
    const other = wrap.querySelector('#other')!
    expect(target.getAttribute('aria-invalid')).toBe('true')
    expect(other.hasAttribute('aria-invalid')).toBe(false)
    expect(target.getAttribute('aria-describedby') || '').toContain(wrap.querySelector('p')!.id)
  })

  it('多控件但无 label[for] 命中时，全部控件关联', async () => {
    const wrap = document.createElement('div')
    wrap.innerHTML = `
      <label>无 for 标签</label>
      <input id="a" />
      <input id="b" />
      <p ${FIELD_ERROR_MARKER}>字段错误</p>
    `
    document.body.appendChild(wrap)
    dispose = installFormErrorA11y(document.body)
    await flush()
    expect(wrap.querySelector('#a')!.getAttribute('aria-invalid')).toBe('true')
    expect(wrap.querySelector('#b')!.getAttribute('aria-invalid')).toBe('true')
  })

  it('错误文本不在任何含控件容器内时安静忽略（findControls 返回空）', async () => {
    const p = document.createElement('p')
    p.setAttribute(FIELD_ERROR_MARKER, '')
    p.textContent = '孤立错误'
    document.body.appendChild(p)
    dispose = installFormErrorA11y(document.body)
    await flush()
    expect(p.getAttribute('role')).toBe('alert')
    expect(p.id).toBeTruthy()
  })
})
