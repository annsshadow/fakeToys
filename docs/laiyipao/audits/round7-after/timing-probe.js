// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(async function(){var t=localStorage.getItem('lyp_token');var shown=document.body.innerText.indexOf('NO_HISTORY')>=0;var r=await fetch('http://127.0.0.1:8080/api/v1/me/recommendations?context=skills',{headers:{Authorization:'Bearer '+t}});var j=await r.json();var d=j.data||j;return 'TIMING '+JSON.stringify({pageShowsNoHistory:shown,manualCode:(d.empty_reason&&d.empty_reason.code)||'',manualInsights:(d.insights||[]).length,tokenLen:(t||'').length,keys:Object.keys(localStorage)})})()
