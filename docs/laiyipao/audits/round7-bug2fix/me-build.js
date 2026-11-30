// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(async function(){var t=localStorage.getItem('lyp_token');var r=await fetch('http://127.0.0.1:8080/api/v1/me',{headers:{Authorization:'Bearer '+t}});var j=await r.json();var d=j.data||j;var b=d.build||d.snapshot||d.loadout||{};var sk=b.skills||d.skills||{};var slots={};Object.keys(sk).forEach(function(k){var v=sk[k];slots[v.id]=v.slot});return 'ME '+JSON.stringify({status:r.status,skillSlots:slots,equipment:b.equipment||d.equipment||null,userId:d.user_id})})()
