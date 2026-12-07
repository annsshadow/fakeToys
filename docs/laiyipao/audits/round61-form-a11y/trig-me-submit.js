// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var i=document.querySelectorAll("input");if(i.length>=2){i[0].value="wrongoldpass";i[0].dispatchEvent(new Event("input",{bubbles:true}));i[1].value="newpassword12345";i[1].dispatchEvent(new Event("input",{bubbles:true}));}var b=document.querySelectorAll(".btn");for(var k=0;k<b.length;k++){if((b[k].innerText||"").trim()==="确认修改"){b[k].click();return "CLICKED_SUBMIT";}}return "NO_BTN";})()