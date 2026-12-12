// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var q=function(s){return document.querySelector(s)};var qa=function(s){return [].slice.call(document.querySelectorAll(s))};var p=window.__LYP_PROBE__||{};var u=location.href;var t=document.body.innerText||'';
var base={url:u,title:document.title,isLogin:u.indexOf('/login')>=0,bodyLen:t.length,hasToken:!!localStorage.getItem('lyp_token'),
pe:(p.pageErrors||[]).length,ce:(p.consoleErrors||[]).length,af:(p.apiFailures||[]).length,fr:(p.failedRequests||[]).length};
if(u.indexOf('index')>=0){base.guide=q('.first-run-guide')?(q('.first-run-guide').innerText||'').trim().slice(0,160):null;base.honest=t.indexOf('元素侧是主力')>=0&&t.indexOf('权重上限')>=0;base.falseClaim=t.indexOf('攻击力无关')>=0;}
if(u.indexOf('stage')>=0){base.starRule=q('.star-rule-card')?(q('.star-rule-card').innerText||'').trim().replace(/\s+/g,' ').slice(0,220):null;base.milestones=qa('.diff-milestone').length;base.legend=qa('.diff-legend-item').map(function(e){return(e.innerText||'').trim()});base.threats=qa('.threat-tag').length;}
if(u.indexOf('battle')>=0){base.reactionFeed=q('.reaction-feed')?(q('.reaction-feed').innerText||'').trim().replace(/\s+/g,' ').slice(0,200):null;base.nextLevel=q('.next-level-btn')?(q('.next-level-btn').innerText||'').trim():null;base.timeBudget=q('.time-budget')?(q('.time-budget').innerText||'').trim():null;base.starGap=q('.star-gap-text')?(q('.star-gap-text').innerText||'').trim():null;base.settleAttr=q('.settle-attribution')?(q('.settle-attribution').innerText||'').trim().slice(0,200):null;base.canvas=qa('canvas').length;base.cardFeedback=t.indexOf('取卡')>=0||t.indexOf('反应伤害占比')>=0;}
if(u.indexOf('skills')>=0||u.indexOf('equipment')>=0||u.indexOf('gems')>=0){base.impact=qa('.r7-impact').length;base.impactTitle=q('.r7-impact-title')?(q('.r7-impact-title').innerText||'').trim():null;}
return JSON.stringify(base);})()