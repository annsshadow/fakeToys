// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){
  try {
    localStorage.setItem('lyp_token','__TOKEN__');
    localStorage.removeItem('lyp_token_exp');
  } catch(_) {}
  if (window.__LYP_PROBE__) return;
  var p = { pageErrors: [], consoleErrors: [], failedRequests: [], apiFailures: [], recResponses: [], startedAt: Date.now() };
  window.__LYP_PROBE__ = p;
  function rec(u,res){ try { if (u && (u.indexOf('recommendations')>=0 || u.indexOf('/impact')>=0)) p.recResponses.push({ url:u, status:res.status, ts:Date.now() }); } catch(_){} }
  window.addEventListener('error', function(e){ try { p.pageErrors.push({msg:e.message,src:e.filename,line:e.lineno,ts:Date.now()}); } catch(_){} });
  window.addEventListener('unhandledrejection', function(e){ try { p.pageErrors.push({msg:'unhandledrejection: '+(e.reason&&e.reason.message?e.reason.message:String(e.reason)),ts:Date.now()}); } catch(_){} });
  var oe=console.error; console.error=function(){ try{ p.consoleErrors.push([].map.call(arguments,function(a){return (a&&a.message)?a.message:String(a)}).join(' ')); }catch(_){} return oe.apply(console,arguments); };
  var of=window.fetch; if(of){ window.fetch=function(){ var u=arguments[0]; u=(typeof u==='string')?u:(u&&u.url)?u.url:''; return of.apply(this,arguments).then(function(r){ try{ rec(u,r); if(r.status>=400) p.apiFailures.push({url:u,status:r.status,ts:Date.now()}); }catch(_){} return r; }).catch(function(e){ try{ p.failedRequests.push({url:u,err:String(e),ts:Date.now()}); }catch(_){} throw e; }); }; }
  var oo=XMLHttpRequest.prototype.open, os=XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open=function(m,u){ this.__lypUrl=u; return oo.apply(this,arguments); };
  XMLHttpRequest.prototype.send=function(){ var s=this; this.addEventListener('load',function(){ try{ rec(s.__lypUrl,s); if(s.status>=400) p.apiFailures.push({url:s.__lypUrl,status:s.status,ts:Date.now()}); }catch(_){} }); this.addEventListener('error',function(){ try{ p.failedRequests.push({url:s.__lypUrl,err:'network error',ts:Date.now()}); }catch(_){} }); return os.apply(this,arguments); };
})();
