// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 可访问的本地输入对话框：统一管理写操作前的参数录入，替代原生 prompt。
import { FormDialog, type FormField } from '@oa4rust/ui'
import { defineComponent, h, ref } from 'vue'

type Pending = {
  resolve: (value: string | null) => void
  title: string
  label: string
  defaultValue: string
  fields: FormField[]
  model: Record<string, string>
}

const pending: Pending[] = []
const open = ref(false)
const busy = ref(false)
const title = ref('输入')
const fields = ref<FormField[]>([])
const model = ref<Record<string, string>>({})

function settle(value: string | null): void {
  const current = pending.shift()
  if (current) current.resolve(value)
  open.value = pending.length > 0
  if (current && pending.length > 0) activate(pending[0])
}

function activate(next: Pending): void {
  title.value = next.title
  fields.value = next.fields
  model.value = { ...next.model }
  open.value = true
}

function onCancel(): void {
  settle(null)
}

function onSubmit(): void {
  const key = fields.value[0]?.key
  const value = key ? String(model.value[key] ?? '') : ''
  settle(value)
}

const LocalPromptHost = defineComponent({
  name: 'LocalPromptHost',
  setup() {
    return () =>
      h(FormDialog, {
        open: open.value,
        title: title.value,
        fields: fields.value,
        modelValue: model.value,
        loading: busy.value,
        confirmText: '确定',
        cancelText: '取消',
        onSubmit,
        onCancel,
      })
  },
})

function localPrompt(message: string, defaultValue = ''): Promise<string | null> {
  return new Promise((resolve) => {
    const label = String(message ?? '').trim() || '请输入'
    const cleanDefault = defaultValue == null ? '' : String(defaultValue)
    const field: FormField = { key: 'value', label, type: 'text', required: false, placeholder: cleanDefault }
    pending.push({ resolve, title: label, label, defaultValue: cleanDefault, fields: [field], model: { value: cleanDefault } })
    if (!open.value && pending.length === 1) activate(pending[0])
  })
}

export { LocalPromptHost, localPrompt }
