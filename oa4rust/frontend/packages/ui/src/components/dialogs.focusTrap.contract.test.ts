// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #552/#553：FormDialog / ConfirmDialog 打开后必须安装焦点陷阱（flush:'post'），
 * 关闭后焦点归还触发元素（restoreTo），Tab 不逃逸到背景页。
 */
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { createApp, defineComponent, h, nextTick, ref } from 'vue'
import ConfirmDialog from './ConfirmDialog.vue'
import FormDialog from './FormDialog.vue'

async function settle(): Promise<void> {
  for (let i = 0; i < 5; i++) await nextTick()
}

function pressTab(target: Element, shift = false): KeyboardEvent {
  const evt = new KeyboardEvent('keydown', { key: 'Tab', shiftKey: shift, bubbles: true, cancelable: true })
  target.ownerDocument.dispatchEvent(evt)
  return evt
}

function isInsidePanel(): boolean {
  const panel = document.querySelector('.o2-dialog')
  return !!panel && !!document.activeElement && panel.contains(document.activeElement)
}

let app: ReturnType<typeof createApp> | null = null
let host: HTMLElement | null = null

beforeEach(() => {
  document.body.innerHTML = `<button id="opener">打开对话框</button><button id="bg-after">背景</button>`
  ;(document.getElementById('opener') as HTMLButtonElement).focus()
})
afterEach(() => {
  app?.unmount()
  app = null
  host?.remove()
  host = null
  document.body.innerHTML = ''
})

function mountDialog(dialog: typeof FormDialog | typeof ConfirmDialog, initialOpen = false): { open: ReturnType<typeof ref<boolean>> } {
  const open = ref(initialOpen)
  const props = dialog === FormDialog
    ? { title: '表单', fields: [{ key: 'name', label: '名称' }], modelValue: { name: '' } }
    : { title: '确认', message: '确定吗？' }
  host = document.createElement('div')
  document.body.appendChild(host)
  const wrapper = defineComponent({
    setup() {
      return () => h('div', [
        h(dialog, { ...props, open: open.value, onCancel: () => (open.value = false) }),
      ])
    },
  })
  app = createApp(wrapper)
  app.mount(host)
  return { open }
}

describe.each([
  { name: 'FormDialog', component: FormDialog as typeof FormDialog | typeof ConfirmDialog },
  { name: 'ConfirmDialog', component: ConfirmDialog as typeof FormDialog | typeof ConfirmDialog },
])('$name 焦点陷阱与归还（#552/#553）', ({ component }) => {
  it('open 切换后焦点进入面板、Tab 在面板内循环、关闭后归还触发元素', async () => {
    const opener = document.getElementById('opener') as HTMLButtonElement
    const { open } = mountDialog(component, false)
    await settle()
    expect(document.activeElement).toBe(opener)

    open.value = true
    await settle()
    expect(document.querySelector('.o2-dialog')).not.toBeNull()
    expect(isInsidePanel(), '打开后焦点应进入面板，不能停留在背景按钮').toBe(true)

    const buttons = Array.from(document.querySelectorAll<HTMLButtonElement>('.o2-dialog button:not([disabled])'))
    expect(buttons.length).toBeGreaterThan(1)
    buttons[buttons.length - 1].focus()
    const evt = pressTab(buttons[buttons.length - 1])
    expect(evt.defaultPrevented, 'Tab 不应逃逸到背景页').toBe(true)
    expect(isInsidePanel()).toBe(true)

    open.value = false
    await settle()
    expect(document.querySelector('.o2-dialog'), '关闭后弹层应移除').toBeNull()
    expect(document.activeElement, '关闭后焦点应归还触发元素').toBe(opener)
  })

  it('open 初值即为 true 时同样安装陷阱并在关闭后归还焦点', async () => {
    const opener = document.getElementById('opener') as HTMLButtonElement
    const { open } = mountDialog(component, true)
    await settle()
    expect(isInsidePanel(), '初始即打开时也需要焦点陷阱').toBe(true)

    open.value = false
    await settle()
    expect(document.activeElement).toBe(opener)
  })
})
