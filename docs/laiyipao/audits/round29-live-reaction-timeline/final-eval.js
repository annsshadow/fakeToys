// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { const p=window.__LYP_PROBE__||{}; const r=document.querySelector('.result-title'); const hn=document.querySelector('.hash-note'); return JSON.stringify({result:r?r.textContent.trim():'',hash:hn?hn.textContent.trim().slice(0,160):'',settle:(p.settleResponses||[]).slice(-3),hashResponses:(p.hashResponses||[]).slice(-5),pe:(p.pageErrors||[]).length,ce:(p.consoleErrors||[]).length,af:(p.apiFailures||[]).length,fr:(p.failedRequests||[]).length,peList:(p.pageErrors||[]).slice(0,3),afList:(p.apiFailures||[]).slice(0,3)}); })()
