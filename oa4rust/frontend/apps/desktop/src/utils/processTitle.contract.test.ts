// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import {
  conversationOrdinal,
  displayConversationName,
  displayConversationPreview,
  displayProcessName,
  displayTodoTitle,
  foldRawKeySubtext,
  isRawConversationName,
  isRawProcessKey,
  shortId,
} from './processTitle'

describe('isRawProcessKey（原始键识别）', () => {
  it('start: 前缀', () => {
    expect(isRawProcessKey('start:abc')).toBe(true)
    expect(isRawProcessKey('START:abc')).toBe(true)
  })

  it('各种机器前缀', () => {
    for (const key of [
      's3-process-1',
      'work-42',
      'work-reject-7',
      'probe-w-1',
      'task-9',
      'process-3',
      'node-5',
      'job-2',
      'snap-8',
      'activity-1',
      'reply-4',
      'data-6',
    ]) {
      expect(isRawProcessKey(key)).toBe(true)
    }
  })

  it('UUID/十六进制长键', () => {
    expect(isRawProcessKey('550e8400e29b41d4a716446655440000')).toBe(true)
    expect(isRawProcessKey('a1234567890abcde')).toBe(true)
  })

  it('人类可读名称不是原始键', () => {
    expect(isRawProcessKey('请假审批')).toBe(false)
    expect(isRawProcessKey('报销流程 2026')).toBe(false)
    expect(isRawProcessKey('short')).toBe(false)
  })
})

describe('isRawConversationName', () => {
  it('im-conv-<ts>-<rand>', () => {
    expect(isRawConversationName('im-conv-1700000000000-abc123')).toBe(true)
    expect(isRawConversationName('IM-CONV-123-xYz')).toBe(true)
  })

  it('UUID 形态', () => {
    expect(isRawConversationName('550e8400-e29b-41d4-a716-446655440000')).toBe(true)
  })

  it('真人姓名不是机器键', () => {
    expect(isRawConversationName('张三')).toBe(false)
    expect(isRawConversationName('产品讨论组')).toBe(false)
  })
})

describe('shortId（长键折叠）', () => {
  it('空值返回空串', () => {
    expect(shortId()).toBe('')
    expect(shortId('')).toBe('')
    expect(shortId(undefined)).toBe('')
  })

  it('短键原样返回', () => {
    expect(shortId('work-123')).toBe('work-123')
    expect(shortId('123456789012345678901234')).toBe('123456789012345678901234')
  })

  it('超过24字符折叠中间', () => {
    const result = shortId('1234567890123456789012345')
    expect(result).toBe('123456789012…89012345')
  })
})

describe('displayTodoTitle（业务名优先，原始键回退类型名）', () => {
  it('标题可读直接返回', () => {
    expect(displayTodoTitle('请假申请')).toBe('请假申请')
  })

  it('标题是原始键时用可读的 processName', () => {
    expect(displayTodoTitle('work-42', '报销审批')).toBe('报销审批')
  })

  it('全是原始键按前缀回退类型名', () => {
    expect(displayTodoTitle('work-reject-7')).toBe('退回工作')
    expect(displayTodoTitle('work-42')).toBe('工作实例')
    expect(displayTodoTitle('start:abc')).toBe('运行闭环')
    expect(displayTodoTitle('task-9')).toBe('流程任务')
  })

  it('无候选时用自定义 fallback', () => {
    expect(displayTodoTitle(undefined, undefined, '自定义默认')).toBe('自定义默认')
    expect(displayTodoTitle('  ', '  ', '自定义默认')).toBe('自定义默认')
  })
})

describe('foldRawKeySubtext', () => {
  it('原始键生成副文本', () => {
    expect(foldRawKeySubtext('work-42')).toBe('流程 · work-42')
  })

  it('可读标题不生成副文本', () => {
    expect(foldRawKeySubtext('请假审批')).toBe('')
    expect(foldRawKeySubtext()).toBe('')
  })
})

describe('displayProcessName', () => {
  it('空名回退', () => {
    expect(displayProcessName()).toBe('未命名流程')
    expect(displayProcessName('  ')).toBe('未命名流程')
  })

  it('无机器键片段时原样返回', () => {
    expect(displayProcessName('请假审批流')).toBe('请假审批流')
  })

  it('剥掉拼入的机器键片段', () => {
    expect(displayProcessName('S3 流程 s3-process-123')).toBe('S3 流程')
    expect(displayProcessName('审批 work-42 流程 task-9')).toBe('审批 流程')
  })

  it('全是不可读片段时回退', () => {
    expect(displayProcessName('work-42 task-9')).toBe('未命名流程')
  })
})

describe('conversationOrdinal / displayConversationName / displayConversationPreview', () => {
  it('序号稳定且落在 1-99', () => {
    expect(conversationOrdinal('conv-a')).toBe(conversationOrdinal('conv-a'))
    for (const id of ['a', 'b', 'conv-1', '', '很长的会话标识']) {
      const ordinal = conversationOrdinal(id)
      expect(ordinal).toBeGreaterThanOrEqual(1)
      expect(ordinal).toBeLessThanOrEqual(99)
    }
  })

  it('空名返回未命名会话', () => {
    expect(displayConversationName()).toBe('未命名会话')
    expect(displayConversationName('  ')).toBe('未命名会话')
  })

  it('真人姓名原样', () => {
    expect(displayConversationName('张三')).toBe('张三')
  })

  it('机器会话名按类型派生稳定名', () => {
    const name = displayConversationName('im-conv-1700000000000-abc', 'group', 'conv-x')
    expect(name).toBe(`群聊 ${conversationOrdinal('conv-x')}`)
    const single = displayConversationName('550e8400-e29b-41d4-a716-446655440000', undefined, 'id-1')
    expect(single).toBe(`单聊 ${conversationOrdinal('id-1')}`)
  })

  it('会话摘要：真实消息优先，机器键/空值引导开始对话', () => {
    expect(displayConversationPreview('你好，在吗')).toBe('你好，在吗')
    expect(displayConversationPreview('im-conv-123-abc')).toBe('暂无消息，点击开始对话')
    expect(displayConversationPreview('  ')).toBe('暂无消息，点击开始对话')
    expect(displayConversationPreview()).toBe('暂无消息，点击开始对话')
  })
})
