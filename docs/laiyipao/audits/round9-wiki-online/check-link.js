// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){
  var a=document.querySelector('.wiki-link');
  return a?('LINK_YES href='+(a.getAttribute('href')||'')):'LINK_NO';
})()