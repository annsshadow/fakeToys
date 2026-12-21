// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t996 · 把全局 modalFocus 机制推广到手写抽屉（`.o2-drawer-panel`）。
 *
 * 手写抽屉（人员详情、抄送、文档详情/编辑、文件预览）用自己的类名而不是
 * `.modal-overlay` 家族，此前完全不在 installViewModalManager 的管理范围：
 * 打开后焦点留在背景、Tab 可逃逸、Esc 无效、关闭不还焦点。
 *
 * 本测试真挂载一个与视图同构的抽屉宿主（`.o2-drawer-panel` + `.o2-drawer-close`
 * + role=dialog + aria-label + 两个内部按钮），安装真实的管理器并断言：
 *  - 打开后焦点进入抽屉；
 *  - Tab 在抽屉内循环（末元素 → 首元素）；
 *  - Escape 关闭抽屉并把焦点还给触发按钮。
 */
// @vitest-environment jsdom
import { createApp, defineComponent, h, nextTick, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { installViewModalManager } from './modalFocus'

const DrawerHost = defineComponent({
  setup() {
    const open = ref(false)
    return () =>
      h('div', [
        h(
          'button',
          {
            id: 'trigger',
            onClick: () => {
              open.value = true
            },
          },
          '打开抽屉',
        ),
        open.value ? h('div', { class: 'o2-drawer-backdrop' }) : null,
        open.value
          ? h(
              'section',
              { class: 'o2-card o2-drawer-panel', role: 'dialog', 'aria-label': '测试抽屉' },
              [
                h(
                  'button',
                  {
                    class: 'o2-drawer-close',
                    'aria-label': '关闭',
                    onClick: () => {
                      open.value = false
                    },
                  },
                  '×',
                ),
                h('button', { class: 'inner-a' }, 'A'),
                h('button', { class: 'inner-b' }, 'B'),
              ],
            )
          : null,
      ])
  },
})

let dispose: (() => void) | null = null
let host: HTMLElement | null = null

async function flush(): Promise<void> {
  for (let i = 0; i < 5; i++) {
    await nextTick()
    await Promise.resolve()
  }
  await new Promise((r) => setTimeout(r, 0))
}

async function mountAndOpen(): Promise<void> {
  document.body.innerHTML = ''
  host = document.createElement('div')
  document.body.appendChild(host)
  createApp(DrawerHost).mount(host)
  dispose = installViewModalManager()
  const trigger = host.querySelector('#trigger') as HTMLButtonElement
  trigger.focus()
  trigger.click()
  await flush()
}

function panel(): HTMLElement {
  const el = document.querySelector('.o2-drawer-panel') as HTMLElement | null
  if (!el) throw new Error('抽屉未渲染')
  return el
}

function pressTab(): void {
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }))
}

function pressEscape(): void {
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
}

beforeEach(() => {
  document.body.innerHTML = ''
})

afterEach(() => {
  dispose?.()
  dispose = null
  host?.remove()
  host = null
  document.body.innerHTML = ''
})

describe('modalFocus 推广到手写抽屉（t996）', () => {
  it('① 抽屉打开后焦点进入抽屉', async () => {
    await mountAndOpen()
    expect(panel().contains(document.activeElement), '焦点必须进入抽屉').toBe(true)
  })

  it('② Tab 在抽屉内循环：末元素之后回到首元素', async () => {
    await mountAndOpen()
    const last = panel().querySelector('.inner-b') as HTMLButtonElement
    last.focus()
    pressTab()
    await flush()
    const first = panel().querySelector('.o2-drawer-close') as HTMLButtonElement
    expect(document.activeElement, 'Tab 不得逃出抽屉').toBe(first)
  })

  it('③ Escape 关闭抽屉，焦点回到触发按钮', async () => {
    await mountAndOpen()
    const trigger = document.querySelector('#trigger') as HTMLButtonElement
    pressEscape()
    await flush()
    expect(document.querySelector('.o2-drawer-panel'), 'Escape 必须关闭抽屉').toBeNull()
    expect(document.activeElement, '焦点必须还给触发元素').toBe(trigger)
  })
})
