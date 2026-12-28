"use strict";
function showContextMenu(menu,e){
  if(!menu.classList.contains("cascade")){
    menu.classList.add("cascade");
    const group=document.createElement("div"),trigger=document.createElement("button");
    group.id=menu.id+"Actions";group.hidden=true;
    group.append(...menu.children);
    const arrow=document.createElement("i");
    icon(arrow,"right");
    trigger.append("FastZip",arrow);
    trigger.setAttribute("aria-controls",group.id);
    trigger.setAttribute("aria-expanded","false");
    menu.append(trigger,group);
    function close(){
      group.hidden=true;
      trigger.setAttribute("aria-expanded","false");
    }
    function open(focus){
      group.hidden=false;
      trigger.setAttribute("aria-expanded","true");
      const rect=menu.getBoundingClientRect();
      group.style.left=(rect.right+group.offsetWidth+6>innerWidth?-group.offsetWidth+2:rect.width-2)+"px";
      group.style.top=Math.min(0,innerHeight-rect.top-group.offsetHeight-6)+"px";
      if(focus)group.querySelector("button:not([hidden]):enabled")?.focus();
    }
    trigger.onpointerenter=()=>open(false);
    trigger.onclick=()=>open(true);
    menu.onpointerleave=()=>{if(document.activeElement===trigger)close();};
    menu.onbeforetoggle=close;
    menu.onkeydown=event=>{
      if(event.key==="ArrowLeft"||event.key==="Escape"&&!group.hidden){
        event.preventDefault();close();trigger.focus();
      }else if(["ArrowRight","ArrowDown","ArrowUp"].includes(event.key)){
        event.preventDefault();
        if(event.target===trigger)return open(true);
        const buttons=[...group.querySelectorAll("button:not([hidden]):enabled")];
        const offset=event.key==="ArrowUp"?-1:1;
        buttons[(buttons.indexOf(event.target)+offset+buttons.length)%buttons.length]?.focus();
      }
    };
  }
  menu.showPopover();
  menu.style.left=Math.max(4,Math.min(e.clientX,innerWidth-menu.offsetWidth-6))+"px";
  menu.style.top=Math.max(4,Math.min(e.clientY,innerHeight-menu.offsetHeight-6))+"px";
  menu.firstElementChild.focus();
}
function createArchiveView(){
  const rows=$("archiveRows"), menu=$("entryMenu");
  let chosen=new Set(), folderClick=null, drag=null;
  const collator=new Intl.Collator("ja",{numeric:true}), height=44;
  let path="",entries=[],prefix="",folder=[],visible=[],order="name",direction=1;
  let generation=0,loading=false,errorText="",first=-1,anchor=-1,cursor=-1;
  let bytes=0,visibleBytes=0,totalBytes=0,firstFile=0,matchNames=nameSearch(),savedScroll=0;
  document.addEventListener("visibilitychange",()=>{if(document.hidden)matchNames=nameSearch();});
  const active=()=>!$("browser").hidden;
  const canConfigure=()=>!errorText&&(loading||entries.length>0);
  const needsChoice=()=>!chosen.size&&(!!prefix||!!$("search").value||cursor>=0);
  function scope(request){
    const select=$("scope");
    const [some,all]=select.options;
    some.textContent=chosen.size?"選択した "+chosen.size.toLocaleString()+" 項目　"+size(bytes):"対象を選択してください";
    some.disabled=!chosen.size;
    some.hidden=!chosen.size&&!needsChoice();
    all.textContent=loading?"圧縮ファイル全体":("圧縮ファイル全体　"+entries.length.toLocaleString()+" 項目　"+size(totalBytes));
    select.value=request==="all"||some.hidden?"all":"normal";
    select.disabled=some.hidden;
    select.onchange=()=>$("applyOutput").disabled=!canConfigure()||(select.value==="normal"&&!chosen.size);
    select.onchange();
  }
  function reset(){
    cancelDrag();
    folderClick=null;
    if(loading) invoke("stop_scan").catch(()=>{});
    generation++;
    entries=[];folder=[];visible=[];firstFile=0;matchNames=nameSearch();chosen.clear();
    path=prefix=errorText="";loading=false;first=anchor=cursor=-1;bytes=visibleBytes=totalBytes=savedScroll=0;
    $("search").value="";
    searchMode(false);
    rows.replaceChildren();
    menu.hidePopover();
    preview.hide();
  }
  async function show(input){
    if(path===input){
      preview.visible(true);
      rows.scrollTop=savedScroll;
      first=-1;paint();sync();updatePreview();return;
    }
    reset();
    preview.visible(true);
    path=input;
    const token=generation;
    loading=true;
    navigate("");
    try{
      const list=await invoke("browse",{path:input});
      if(token!==generation)return;
      entries=list;
      totalBytes=list.reduce((n,f)=>n+f.size,0);
    }catch(e){
      if(token!==generation)return;
      errorText=String(e);
    }
    loading=false;
    navigate("");
    if(active()&&$("outputDialog").open){
      if(!canConfigure())discardOptions();
      else scope("all");
    }
  }
  function navigate(next,focus=false){
    prefix=next;
    $("root").querySelector("span").textContent=basename(path)+(prefix?"  /  "+prefix.slice(0,-1).replaceAll("/"," / "):"");
    $("root").title=path+"　"+prefix;
    $("root").disabled=!prefix;
    $("up").hidden=$("up").disabled=!prefix;
    const nodes=new Map();
    for(const entry of entries){
      if(!entry.path.startsWith(prefix))continue;
      const rest=entry.path.slice(prefix.length),slash=rest.indexOf("/");
      const name=slash<0?rest:rest.slice(0,slash);
      if(!name)continue;
      let node=nodes.get(name);
      if(!node){
        node={name,size:0,directory:slash>=0||entry.directory,items:null,count:0,checked:0,member:slash<0?entry.path:prefix+name,path};
        nodes.set(name,node);
      }
      // Only groups need an array of descendants. Leaves already have a path and size.
      if(node.directory)(node.items??=[]).push(entry);
      else if(node.count){
        node.items??=[{path:node.member,size:node.size}];
        node.items.push(entry);
      }
      node.count++;
      node.size+=entry.size;
      node.checked+=Number(chosen.has(entry.path));
    }
    folder=Array.from(nodes.values());
    $("search").value="";
    cursor=-1;
    sort();
    if(focus)rows.focus();
  }
  function sort(){
    matchNames=nameSearch();
    const focused=visible[cursor];
    folder.sort((a,b)=>Number(b.directory)-Number(a.directory)||
      direction*((order==="size"?a.size-b.size:0)||collator.compare(a.name,b.name)));
    for(const [key,id] of [["name","sortName"],["size","sortSize"]]){
      const state=order===key?(direction===1?"昇順":"降順"):"";
      $(id).dataset.order=state;
      $(id).setAttribute("aria-label",$(id).textContent+(state?"・"+state:"")+"で並べ替え");
    }
    filter(focused);
  }
  function filter(current=visible[cursor]){
    cancelDrag();
    folderClick=null;
    anchor=-1;
    const term=$("search").value.toLowerCase();
    visible=matchNames(folder,term);
    $("matchCount").textContent=term?visible.length.toLocaleString()+" 件":"";
    // Directories always sort before files, so preview positions are offsets.
    firstFile=0;
    while(firstFile<visible.length&&visible[firstFile].directory)firstFile++;
    visibleBytes=0;
    for(const node of visible)visibleBytes+=node.size;
    cursor=current?visible.indexOf(current):-1;
    const message=loading?"圧縮ファイルを読み込んでいます…":errorText||(visible.length?"":term?"一致する項目がありません":"空の圧縮ファイルまたはフォルダーです");
    $("emptyArchive").hidden=!message;
    $("emptyArchive").textContent=message;
    rows.hidden=!!message;
    rows.scrollTop=0;first=-1;
    if(cursor>=0)reveal();
    paint();sync();
    if(active())updatePreview();
  }
  function sync(){
    let here=0;
    if(chosen.size)for(const n of visible)here+=n.checked;
    $("unselect").hidden=!chosen.size;
    const hidden=chosen.size-here;
    $("itemsLabel").textContent=chosen.size?chosen.size.toLocaleString()+" 項目を選択"+(hidden?"（表示外 "+hidden+"）":"")+"　"+size(bytes):
      visible.length.toLocaleString()+" 項目　"+size(visibleBytes);
    if(active()){
      $("unpack").disabled=!canConfigure()||(!chosen.size&&!visible.length&&!loading);
    }
    syncRows();
  }
  function syncRows(){
    rows.removeAttribute("aria-activedescendant");
    for(const row of rows.querySelectorAll(".member")){
      const i=Number(row.dataset.index),node=visible[i];
      const checked=drag?dragState(i,node):node.checked===node.count;
      row.classList.toggle("chosen",checked);
      row.classList.toggle("pointed",i===cursor);
      row.setAttribute("aria-selected",String(checked));
      const partial=!checked&&node.checked>0&&node.checked<node.count&&(!drag||drag.extend);
      row.classList.toggle("partial",partial);
      row.setAttribute("aria-description",partial?"一部を選択中":"");
      if(i===cursor)rows.setAttribute("aria-activedescendant",row.id);
    }
  }
  function markPath(member,size,on){
    if(on&&!chosen.has(member)){chosen.add(member);bytes+=size;}
    if(!on&&chosen.delete(member))bytes-=size;
  }
  function mark(node,on){
    if(node.items)for(const f of node.items)markPath(f.path,f.size,on);
    else markPath(node.member,node.size,on);
    node.checked=on?node.count:0;
  }
  function clearSelection(){
    if(chosen.size)for(const n of folder)n.checked=0;
    chosen=new Set();bytes=0;anchor=-1;
  }
  function toggle(i,shift,additive){
    const n=visible[i];
    if(shift&&anchor>=0){
      if(!additive){
        const start=anchor;
        clearSelection();
        anchor=start;
      }
      for(let j=Math.min(i,anchor);j<=Math.max(i,anchor);j++)mark(visible[j],true);
    }else{
      if(!additive)clearSelection();
      mark(n,n.checked!==n.count);
      anchor=chosen.size?i:-1;
    }
    cursor=i;
    sync();updatePreview();
  }
  // During drag only paint the viewport. Expand folders into member paths once on release.
  function dragState(i,node){
    const selected=node.checked===node.count;
    if(i<drag.first||i>drag.last)return drag.extend&&selected;
    return !drag.toggle||!selected;
  }
  const cancelDrag=installMarquee(rows,height,{
    begin(e){
      drag={first:0,last:-1,extend:e.ctrlKey||e.shiftKey,toggle:e.ctrlKey};
    },
    range(first,last,backwards){
      drag.first=Math.max(0,first);
      drag.last=Math.min(visible.length-1,last);
      drag.backwards=backwards;
      syncRows();
    },
    end(cancelled){
      if(!drag)return;
      const {first,last,extend,backwards}=drag;
      if(!cancelled){
        if(!extend)clearSelection();
        for(let i=first;i<=last;i++)mark(visible[i],dragState(i,visible[i]));
        anchor=first>last?-1:backwards?last:first;
        cursor=first>last?-1:backwards?first:last;
      }
      drag=null;
      sync();
      if(!cancelled)updatePreview();
    },
    clear(){ $("unselect").click(); }
  });
  function selectAll(on){
    for(const n of visible)mark(n,on);
    anchor=-1;sync();
  }
  function updatePreview(){
    const node=visible[cursor];
    preview.show(node,node&&!node.directory?step:null,cursor-firstFile,visible.length-firstFile);
  }
  function step(delta){
    const i=cursor+delta;
    if(i<firstFile||i>=visible.length)return;
    if(chosen.size>1){
      cursor=i;
      syncRows();updatePreview();
    }else toggle(i,false,false);
    reveal();
  }
  function reveal(){
    if(cursor*height<rows.scrollTop)rows.scrollTop=cursor*height;
    else if((cursor+1)*height>rows.scrollTop+rows.clientHeight)
      rows.scrollTop=(cursor+1)*height-rows.clientHeight;
    paint();
  }
  function inspect(i){
    const node=visible[i];
    if(!node)return;
    if(node.directory)navigate(node.member+"/",true);
    else {cursor=i;syncRows();preview.expand();updatePreview();}
  }
  function context(i,e){
    if(visible[i].checked!==visible[i].count)toggle(i,false,false);
    showContextMenu(menu,e);
  }
  function makeRow(node,i){
    const el=document.createElement("div");
    el.className="member"+(node.directory?" folder":"");
    el.dataset.index=i;el.id="member-"+i;
    el.setAttribute("role","option");
    el.setAttribute("aria-setsize",visible.length);
    el.setAttribute("aria-posinset",i+1);
    el.setAttribute("aria-label",node.name+" "+(node.directory?"フォルダー ":"")+size(node.size));
    const label=document.createElement("span"),symbol=document.createElement("i");
    FZ.fileIcon(symbol,node.name,node.directory);
    label.className="filename";
    const dot=node.name.lastIndexOf(".");
    const term=$("search").value;
    const hit=term?node.name.toLowerCase().indexOf(term.toLowerCase()):-1;
    if(hit>=0){
      const mark=document.createElement("mark");
      mark.textContent=node.name.slice(hit,hit+term.length);
      label.append(node.name.slice(0,hit),mark,node.name.slice(hit+term.length));
    }else if(!node.directory&&dot>0&&node.name.length-dot<=10){
      const stem=document.createElement("span");
      stem.className="ellipsis";
      stem.textContent=node.name.slice(0,dot);
      label.append(stem,node.name.slice(dot));
    }else label.textContent=node.name;
    el.title=node.name;
    const amount=document.createElement("small");
    amount.textContent=size(node.size);
    el.append(symbol,label,amount);
    el.onclick=e=>{
      rows.focus({preventScroll:true});
      // A double-click enters the folder without implicitly selecting all its descendants.
      if(node.directory&&!e.ctrlKey&&!e.shiftKey&&e.detail===1)folderClick={node,chosen,bytes};
      else if(e.detail!==2)folderClick=null;
      toggle(i,e.shiftKey,e.ctrlKey);
    };
    el.ondblclick=e=>{
      if(e.ctrlKey||e.shiftKey)return;
      if(folderClick?.node===node)({chosen,bytes}=folderClick);
      inspect(i);
    };
    el.oncontextmenu=e=>{e.preventDefault();rows.focus({preventScroll:true});context(i,e);};
    return el;
  }
  function paint(){
    const start=Math.max(0,Math.floor(rows.scrollTop/height/16)*16-16);
    if(first===start)return;
    first=start;
    const end=Math.min(visible.length,start+Math.ceil(rows.clientHeight/height)+48);
    const pad=n=>{const el=document.createElement("div");el.style.height=n*height+"px";return el;};
    rows.replaceChildren(pad(start),...visible.slice(start,end).map((node,j)=>makeRow(node,start+j)),pad(visible.length-end));
    syncRows();
  }
  rows.onscroll=paint;
  new ResizeObserver(()=>{if(active()){first=-1;paint();}}).observe(rows);
  function searchMode(open){
    $("searchBox").hidden=!open;
    $("find").setAttribute("aria-expanded",String(open));
    if(open){$("search").focus();$("search").select();}
    else if($("search").value){$("search").value="";filter();}
  }
  $("find").onclick=()=>searchMode($("searchBox").hidden);
  $("hideSearch").onclick=()=>{searchMode(false);$("find").focus();};
  $("search").onkeydown=e=>{
    if(e.isComposing)return;
    if(e.key==="Escape"){e.preventDefault();$("hideSearch").click();}
    if((e.key==="Enter"||e.key==="ArrowDown")&&!e.ctrlKey&&visible.length){
      e.preventDefault();
      cursor=anchor=0;
      rows.focus();reveal();syncRows();updatePreview();
    }
  };
  $("search").oninput=()=>filter();
  $("unselect").onclick=()=>{clearSelection();cursor=-1;sync();updatePreview();};
  $("up").onclick=()=>navigate(prefix.slice(0,prefix.lastIndexOf("/",prefix.length-2)+1),true);
  $("root").onclick=()=>navigate("",true);
  for(const key of ["name","size"])$(key==="name"?"sortName":"sortSize").onclick=()=>{
    direction=order===key?-direction:1;order=key;sort();
  };
  $("takeSelected").onclick=()=>{menu.hidePopover();$("unpack").click();};
  $("takeAll").onclick=()=>{menu.hidePopover();configure("all");};
  document.addEventListener("keydown",e=>{
    if(drag){e.preventDefault();return;}
    if(e.defaultPrevented||!active()||e.isComposing||document.querySelector("dialog[open],:popover-open")||e.target.matches("input,select"))return;
    if(e.ctrlKey&&e.key.toLowerCase()==="a"){e.preventDefault();selectAll(true);return;}
    if(e.ctrlKey&&e.key.toLowerCase()==="f"){e.preventDefault();searchMode(true);return;}
    if(e.key==="Escape"&&!$("searchBox").hidden){e.preventDefault();$("hideSearch").click();return;}
    if(e.key==="Escape"){e.preventDefault();$("unselect").click();return;}
    if(e.key==="Backspace"){e.preventDefault();$(prefix?"up":"archiveBack").click();return;}
    if(e.target!==rows||!visible.length||e.ctrlKey)return;
    const i=Math.max(0,cursor);
    if(["ArrowDown","ArrowUp","Home","End"].includes(e.key)){
      const next=e.key==="Home"?0:e.key==="End"?visible.length-1:Math.max(0,Math.min(visible.length-1,cursor+(e.key==="ArrowDown"?1:-1)));
      if(e.shiftKey)toggle(next,true,false);
      else {cursor=anchor=next;syncRows();updatePreview();}
      reveal();
    }else if(e.key===" ")toggle(i,e.shiftKey,true);
    else if(e.key==="Enter")inspect(i);
    else if(e.key==="ContextMenu"||(e.key==="F10"&&e.shiftKey)){
      const rect=rows.getBoundingClientRect();context(i,{clientX:rect.left+48,clientY:rect.top+Math.max(0,i*height-rows.scrollTop)});
    }else return;
    e.preventDefault();
  });
  return {show,reset,updatePreview,scope,canConfigure,selected:()=>chosen.size?[...chosen]:null,
    leave(){cancelDrag();savedScroll=rows.scrollTop;preview.hide();},
    clear(){clearSelection();sync();}};
}
