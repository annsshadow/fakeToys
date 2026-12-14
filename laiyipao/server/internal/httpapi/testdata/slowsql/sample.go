// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// C11 审计器 fixture：仅含 SQL 文本样本，不连库、不执行。
package slowsql

const (
	bounded   = "SELECT * FROM legit_bounded WHERE id=$1 LIMIT 10"
	unbounded = "SELECT * FROM legit_unbounded WHERE id=$1"
)
