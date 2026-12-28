// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 界面用词表的契约守卫（2026-10-21 P6-5）。
 *
 * 这个文件存在的理由就是「同一个东西在两个页面叫两个名字」——所以测试要钉的
 * 不是「查得到」，而是两条更硬的约束：
 *
 * 1. **已知 key 必须翻成中文且与原 key 不同**。若某条写成 `coin: 'coin'`
 *    （复制粘贴漏改），查得到、也不报错，但玩家看到的仍是英文 key，
 *    与「回落原样返回」的分支在界面上无法区分。
 * 2. **未知 key 必须原样返回**。返回空串/undefined 会让新道具在界面上显示空白，
 *    而空白看起来像「数量是 0」——比显示英文 key 更误导。
 */
import { describe, expect, it } from 'vitest'
import { affixName, applyElementText, currencyName, payloadName, periodName, qualityName, rewardLabel } from '@/utils/labels'

describe('currencyName', () => {
  it('translates every known currency to a distinct Chinese label', () => {
    const known = {
      coin: '金币',
      gem: '钻石',
      energy: '体力',
      keys: '钥匙',
      revive_token: '复活币',
      mastery_reset: '专精重铸券',
      gem_wash_token: '宝石洗练券',
    }
    for (const [key, label] of Object.entries(known)) {
      expect(currencyName(key)).toBe(label)
      expect(currencyName(key)).not.toBe(key)
    }
  })

  it('returns unknown keys verbatim so new server currencies stay visible', () => {
    expect(currencyName('season_token')).toBe('season_token')
    expect(currencyName('')).toBe('')
  })
})

describe('qualityName', () => {
  it('translates every known quality to a distinct Chinese label', () => {
    for (const [key, label] of Object.entries({
      gray: '灰',
      blue: '蓝',
      purple: '紫',
      red: '红',
      gold: '金',
    })) {
      expect(qualityName(key)).toBe(label)
      expect(qualityName(key)).not.toBe(key)
    }
  })

  it('returns unknown qualities verbatim', () => {
    // 后端新增一档（比如 'rainbow'）时不能显示空白
    expect(qualityName('rainbow')).toBe('rainbow')
  })
})

describe('affixName', () => {
  it('translates every known affix to a distinct Chinese label', () => {
    for (const [key, label] of Object.entries({
      attack: '攻击',
      crit: '暴击',
      crit_multiplier: '暴击倍率',
      element_coef: '元素系数',
      reaction_mult: '反应倍率',
      element_cap: '元素层数',
      heat_cap: '热量上限',
      armor: '护甲',
    })) {
      expect(affixName(key)).toBe(label)
      expect(affixName(key)).not.toBe(key)
    }
  })

  it('returns unknown affixes verbatim', () => {
    expect(affixName('lifesteal')).toBe('lifesteal')
  })

  it('translates every gem affix key emitted by the server (no raw English on owned gems)', () => {
    // 服务端 domain/gems.go 的 SeedGemAffixes 会下发这些 affix key；
    // 背包页用 affixName() 展示已拥有宝石词条，漏一条就出现英文原文。
    const serverGemAffixes = [
      'attack', 'skill_damage', 'crit', 'element_coef',
      'reaction_mult', 'element_cap', 'heat_cap', 'armor',
    ]
    for (const key of serverGemAffixes) {
      expect(affixName(key), `服务端词条 ${key} 必须翻译成中文`).not.toBe(key)
    }
    expect(affixName('skill_damage')).toBe('技能伤害')
  })
})

describe('跨表一致性', () => {
  it('never returns an empty label for any input', () => {
    // 空白标签在界面上会被读成「数量为 0」或「没有该属性」
    for (const fn of [currencyName, qualityName, affixName]) {
      for (const input of ['coin', 'gray', 'attack', 'unknown-key', '']) {
        const out = fn(input)
        expect(out).toBeTypeOf('string')
        if (input !== '') expect(out.length).toBeGreaterThan(0)
      }
    }
  })

  it('keeps currency / quality / affix vocabularies disjoint', () => {
    // 同一个 key 在两张表里给出不同中文，正是 P6-5 要消灭的现象；
    // 这里只断言「没有 key 同时出现在两张表里且译名不同」。
    const pairs: Array<[string, (k: string) => string]> = [
      ['currency', currencyName],
      ['quality', qualityName],
      ['affix', affixName],
    ]
    const seen = new Map<string, string>()
    for (const [name, fn] of pairs) {
      for (const key of ['coin', 'gem', 'gray', 'blue', 'attack', 'crit', 'armor']) {
        const label = fn(key)
        if (label === key) continue // 不在该表里，跳过
        const previous = seen.get(key)
        if (previous) expect(previous, `key ${key} 译名冲突`).toBe(`${name}:${label}`)
        else seen.set(key, `${name}:${label}`)
      }
    }
  })
})

describe('rewardLabel 邮件/奖励上屏', () => {
  // 服务端 mail.go 下发的 reward_json 就是英文 key（DAILY_SUPPLY={"coin":100}、
  // WEEKLY_CHEST={"gem":20}）。mail.vue 曾直接上屏，玩家看到 "coin ×100"；
  // 这条测试钉住「已知货币 key 必须翻中文」这一条真实用户可见的行为。
  it('translates server-issued currency keys instead of showing raw English', () => {
    expect(rewardLabel('{"coin":100}')).toBe('金币 ×100')
    expect(rewardLabel('{"gem":20}')).toBe('钻石 ×20')
    expect(rewardLabel('{"coin":100,"gem":20}')).toBe('金币 ×100，钻石 ×20')
  })

  it('keeps unknown reward keys visible and stays silent on malformed JSON', () => {
    // 服务端新增道具时不能吞掉（显示空白会被读成「数量为 0」）
    expect(rewardLabel('{"season_token":3}')).toBe('season_token ×3')
    expect(rewardLabel('not json')).toBe('')
  })
})

describe('periodName 邮件周期上屏', () => {
  // 服务端 mail.go:32 的 mailPeriods 只认 daily/weekly/onetime 三个英文 key，
  // mail.vue 曾直接上屏 —— 玩家看到 "daily" 而不是「每日」。收敛到这里统一翻译。
  it('translates every server-issued period key into a distinct Chinese label', () => {
    expect(periodName('daily')).toBe('每日')
    expect(periodName('weekly')).toBe('每周')
    expect(periodName('onetime')).toBe('一次性')
  })

  it('keeps unknown periods visible verbatim', () => {
    expect(periodName('biweekly')).toBe('biweekly')
    expect(periodName('')).toBe('')
  })
})

describe('payloadName 商城产出上屏（单一来源）', () => {
  // 商城曾自己写一份 PAYLOAD_CN（续战令/专精点重置/洗练石），与背包的
  // currencyName（复活币/专精重铸券/宝石洗练券）冲突——同一道具两个名字。
  // 这里钉住：道具名必须与 currencyName 完全一致，不再有第二份定义。
  it('uses the same item names as currencyName — no private shop vocabulary', () => {
    for (const key of ['revive_token', 'mastery_reset', 'gem_wash_token', 'coin', 'gem']) {
      expect(payloadName(key), `产出道具 ${key} 必须与背包道具名一致`).toBe(currencyName(key))
    }
    expect(payloadName('revive_token')).toBe('复活币')
    expect(payloadName('mastery_reset')).toBe('专精重铸券')
    expect(payloadName('gem_wash_token')).toBe('宝石洗练券')
  })

  it('keeps gem_instance as a one-gem phrase and unknown keys verbatim', () => {
    expect(payloadName('gem_instance')).toBe('随机宝石 1 颗')
    expect(payloadName('season_token')).toBe('season_token')
  })
})
describe('applyElementText', () => {
  it('无层数与非元素保持诚实文案，不写死层数', () => {
    expect(applyElementText('fire', 0)).toBe('施加焰')
    expect(applyElementText('fire', undefined)).toBe('施加焰')
    expect(applyElementText('unknown', 2)).toBe('不施加元素')
    expect(applyElementText('ice', 3)).toBe('施加冰 ×3 层')
  })
})
