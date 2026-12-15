// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { installProgressA11y } from './progressA11y'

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

describe('progressA11y 补充：比值文本与内联宽度', () => {
  it('进度条文本为「已/总」比值时换算为百分比 aria-valuenow', async () => {
    const bar = document.createElement('div')
    bar.className = 'progress-bar'
    bar.textContent = '3/4'
    document.body.appendChild(bar)
    const handle = installProgressA11y(document.body)
    dispose = handle.dispose
    await flush()
    expect(bar.getAttribute('role')).toBe('progressbar')
    expect(bar.getAttribute('aria-valuenow')).toBe('75')
  })

  it('总数为 0 的比值不换算，valuenow 回退 0', async () => {
    const bar = document.createElement('div')
    bar.className = 'exec-bar'
    bar.textContent = '0/0'
    document.body.appendChild(bar)
    const handle = installProgressA11y(document.body)
    dispose = handle.dispose
    await flush()
    expect(bar.getAttribute('aria-valuenow')).toBe('0')
  })

  it('从填充子元素的内联 width 读取进度', async () => {
    const bar = document.createElement('div')
    bar.className = 'sim-progress'
    bar.innerHTML = '<i style="width: 42%"></i>'
    document.body.appendChild(bar)
    const handle = installProgressA11y(document.body)
    dispose = handle.dispose
    await flush()
    expect(bar.getAttribute('aria-valuenow')).toBe('42')
    expect(bar.getAttribute('aria-label')).toBe('模拟进度')
  })

  it('dispose 还原所有添加的属性，且重复 dispose 幂等', async () => {
    const bar = document.createElement('div')
    bar.className = 'tr-progress'
    bar.textContent = '60%'
    document.body.appendChild(bar)
    const handle = installProgressA11y(document.body)
    await flush()
    expect(bar.getAttribute('aria-valuenow')).toBe('60')
    handle.dispose()
    expect(bar.hasAttribute('role')).toBe(false)
    expect(bar.hasAttribute('aria-valuenow')).toBe(false)
    expect(() => handle.dispose()).not.toThrow()
    dispose = () => {}
  })
})
