// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var bs=document.querySelectorAll("button,.btn,uni-button");for(var k=0;k<bs.length;k++){var t=(bs[k].innerText||"").trim();if(t.indexOf("设置账号密码")>=0){bs[k].click();return "CLICKED_UPGRADE";}}return "NO_BTN";})()