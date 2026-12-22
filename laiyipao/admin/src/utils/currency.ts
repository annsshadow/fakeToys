// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 服务端钱包键的中文标签（兑换码奖励白名单与商城定价都用这份集合）。
 * 权威来源：laiyipao/server/internal/service/service.go:1306-1308 walletColumns
 * 与 :1348-1352 walletTokens；兑换码发奖校验见 internal/service/adminapi.go:1503-1508
 * `redeemRewardCurrencyOK`（walletColumns ∪ walletTokens）。
 *
 * 商城 payload 还接受 equipment_<id>（由 isEquipmentPayloadKey 判定），
 * 但兑换码走 grantWallet，不接受 equipment_*；不要把那类键加到这里。
 * 新增货币键必须先改服务端实际校验，再同步本表。
 */
export const CURRENCY_LABEL: Record<string, string> = {
  coin: '金币',
  gem: '钻石',
  energy: '体力',
  keys: '钥匙',
  revive_token: '复活币',
  mastery_reset: '专精重置',
  gem_wash_token: '宝石洗练',
}

/** 兑换码奖励可用键；顺序与服务端钱包列/道具白名单一致。 */
export const CURRENCY_KEYS: string[] = Object.keys(CURRENCY_LABEL)
