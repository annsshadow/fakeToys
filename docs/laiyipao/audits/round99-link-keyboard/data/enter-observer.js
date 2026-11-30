// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){window.__qaKeys=[];window.__qaNav=[];window.__qaClip=[];document.addEventListener("keydown",function(ev){var a=ev.target;var links=[].slice.call(document.querySelectorAll(".link,[class*=link]"));window.__qaKeys.push({key:ev.key,isLink:links.indexOf(a)>=0,txt:(a&&a.textContent||"").trim().slice(0,24)});},true);try{var nu=uni.navigateTo;uni.navigateTo=function(o){window.__qaNav.push(o&&o.url);return nu.apply(this,arguments)};}catch(e){}try{var sc=uni.setClipboardData;uni.setClipboardData=function(o){window.__qaClip.push(o&&o.data);return sc.apply(this,arguments)};}catch(e){}return "OBS_READY";})()
