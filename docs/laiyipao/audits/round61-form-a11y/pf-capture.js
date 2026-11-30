// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var a=[];var n=document.querySelectorAll("[role=status],[role=alert],[aria-live]");for(var i=0;i<n.length;i++){var e=n[i];var t=String(e.innerText||e.textContent||"").trim();if(t)a.push({role:e.getAttribute("role")||"",live:e.getAttribute("aria-live")||"",cls:String(e.className||"").slice(0,50),text:t.slice(0,100)});}return JSON.stringify({href:location.href,count:a.length,feedback:a});})()