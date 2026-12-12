// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(async function(){var t=localStorage.getItem('lyp_token');var out={};var contexts=['skills','equipment'];for(var i=0;i<contexts.length;i++){var c=contexts[i];var r=await fetch('http://127.0.0.1:8080/api/v1/me/recommendations?context='+c,{headers:{Authorization:'Bearer '+t}});var j=await r.json();var d=j.data||j;out[c]={status:r.status,insights:(d.insights||[]).map(function(x){return {headline:(x.headline||'').slice(0,50),cta:x.cta}})}}return 'CTAP '+JSON.stringify(out)})()
