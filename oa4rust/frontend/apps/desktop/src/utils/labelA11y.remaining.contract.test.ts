// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { installLabelA11y } from './labelA11y'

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

describe('labelA11y 补充：findControl 兄弟遍历与无控件', () => {
  it('控件不在紧邻兄弟，跨过非 labelable 兄弟后建立关联', async () => {
    document.body.innerHTML = `
      <div>
        <label>标题</label>
        <span>装饰</span>
        <input id="real-input" />
      </div>
    `
    dispose = installLabelA11y(document.body)
    await flush()
    const label = document.querySelector('label')!
    const input = document.querySelector('#real-input')!
    expect(label.htmlFor).toBe(input.id)
  })

  it('超过 3 层兄弟才出现的控件不关联（防跨字段误连）', async () => {
    document.body.innerHTML = `
      <div>
        <label>标题</label>
        <span></span><span></span><span></span>
        <input id="too-far" />
      </div>
    `
    dispose = installLabelA11y(document.body)
    await flush()
    const label = document.querySelector('label')!
    expect(label.getAttribute('for')).toBeNull()
  })

  it('label 之后没有任何 labelable 控件时不生成关联', async () => {
    document.body.innerHTML = `<div><label>说明</label><span>纯文本</span></div>`
    dispose = installLabelA11y(document.body)
    await flush()
    expect(document.querySelector('label')!.hasAttribute('for')).toBe(false)
  })
})
