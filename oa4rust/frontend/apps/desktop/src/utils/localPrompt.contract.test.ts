// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
import { beforeEach, describe, expect, it, vi } from 'vitest'

// 用占位组件替换真实 FormDialog：我们不渲染它，只捕获传给它的 props 并触发回调。
vi.mock('@oa4rust/ui', () => ({
  FormDialog: () => null,
}))

type Field = { key: string; label: string; type: string; required: boolean; placeholder: string }
type DialogProps = {
  open: boolean
  title: string
  fields: Field[]
  modelValue: Record<string, string>
  loading: boolean
  confirmText: string
  cancelText: string
  onSubmit: () => void
  onCancel: () => void
}

let localPrompt: typeof import('./localPrompt')['localPrompt']
let LocalPromptHost: typeof import('./localPrompt')['LocalPromptHost']

function dialogProps(): DialogProps {
  const render = (LocalPromptHost as unknown as { setup: () => () => { props: DialogProps } }).setup()
  return render().props
}

beforeEach(async () => {
  vi.resetModules()
  const mod = await import('./localPrompt')
  localPrompt = mod.localPrompt
  LocalPromptHost = mod.LocalPromptHost
})

describe('localPrompt：本地输入对话框队列', () => {
  it('打开对话框，标题/字段/默认值正确，取消 resolve null 并关闭', async () => {
    const p = localPrompt('请输入姓名', '张三')
    const props = dialogProps()
    expect(props.open).toBe(true)
    expect(props.title).toBe('请输入姓名')
    expect(props.fields[0]).toMatchObject({
      key: 'value',
      label: '请输入姓名',
      type: 'text',
      required: false,
      placeholder: '张三',
    })
    expect(props.modelValue).toEqual({ value: '张三' })
    expect(props.confirmText).toBe('确定')
    expect(props.cancelText).toBe('取消')
    expect(props.loading).toBe(false)
    props.onCancel()
    await expect(p).resolves.toBeNull()
    expect(dialogProps().open).toBe(false)
  })

  it('提交时用当前 model 值 resolve', async () => {
    const p = localPrompt('输入内容')
    const props = dialogProps()
    props.modelValue.value = '用户填写的值'
    props.onSubmit()
    await expect(p).resolves.toBe('用户填写的值')
    expect(dialogProps().open).toBe(false)
  })

  it('空消息回退「请输入」，null 默认值回退空串', async () => {
    const p = localPrompt('   ', null as unknown as string)
    const props = dialogProps()
    expect(props.title).toBe('请输入')
    expect(props.fields[0].label).toBe('请输入')
    expect(props.fields[0].placeholder).toBe('')
    expect(props.modelValue).toEqual({ value: '' })
    props.onCancel()
    await p
  })

  it('并发调用排队，逐个激活并 resolve，队列清空后关闭', async () => {
    const p1 = localPrompt('第一个')
    const p2 = localPrompt('第二个')
    let props = dialogProps()
    expect(props.title).toBe('第一个')
    props.onSubmit()
    await expect(p1).resolves.toBe('')
    props = dialogProps()
    expect(props.open).toBe(true)
    expect(props.title).toBe('第二个')
    props.onSubmit()
    await expect(p2).resolves.toBe('')
    expect(dialogProps().open).toBe(false)
  })

  it('无字段时提交 resolve 空串（防御分支）', async () => {
    const p = localPrompt('输入')
    const props = dialogProps()
    props.fields.length = 0
    props.onSubmit()
    await expect(p).resolves.toBe('')
  })
})
