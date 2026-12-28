"use strict";
// Keep coordinates in list space. Virtual rows may be recycled while dragging.
function installMarquee(rows,height,{begin,range,end,clear}){
  const box=document.createElement("div");
  box.className="selectionBox";
  box.hidden=true;
  box.setAttribute("aria-hidden","true");
  rows.parentElement.append(box);
  let down,point,x0,y0,frame,previous,blockClick=false;
  function draw(){
    cancelAnimationFrame(frame);
    const rect=rows.getBoundingClientRect();
    if(!rows.clientHeight)return finish(true);
    const y=point.clientY-rect.top, h=rows.clientHeight;
    const delta=y<18?y-18:y>h-18?y-h+18:0;
    if(delta&&Math.abs(point.clientY-down.clientY)>4){
      const top=rows.scrollTop;
      rows.scrollTop+=Math.sign(delta)*Math.min(28,Math.ceil(Math.abs(delta)/3));
      if(top!==rows.scrollTop)frame=requestAnimationFrame(draw);
    }
    const x=Math.max(0,Math.min(rows.clientWidth,point.clientX-rect.left));
    const y1=Math.max(0,Math.min(h,y));
    const start=Math.max(0,Math.min(h,y0-rows.scrollTop));
    box.style.left=rows.offsetLeft+Math.min(x0,x)+"px";
    box.style.top=rows.offsetTop+Math.min(start,y1)+"px";
    box.style.width=Math.max(1,Math.abs(x-x0))+"px";
    box.style.height=Math.max(1,Math.abs(y1-start))+"px";
    const index=Math.floor((y1+rows.scrollTop)/height),origin=Math.floor(y0/height);
    if(index!==previous){
      previous=index;
      range(Math.min(origin,index),Math.max(origin,index),index<origin);
    }
  }
  function move(e){
    if(e.pointerId!==down.pointerId)return;
    if(!(e.buttons&1))return finish(true);
    if(box.hidden){
      if(Math.hypot(e.clientX-down.clientX,e.clientY-down.clientY)<5)return;
      rows.setPointerCapture(e.pointerId);
      rows.focus({preventScroll:true});
      box.hidden=false;
      blockClick=true;
      begin(down);
    }
    point=e;draw();
  }
  function finish(cancelled){
    if(!down)return;
    const id=down.pointerId;
    down=point=previous=null;
    cancelAnimationFrame(frame);
    window.removeEventListener("pointermove",move);
    window.removeEventListener("pointerup",up);
    window.removeEventListener("pointercancel",up);
    window.removeEventListener("blur",cancel);
    window.removeEventListener("keydown",key,true);
    if(rows.hasPointerCapture(id))rows.releasePointerCapture(id);
    if(!box.hidden){box.hidden=true;end(cancelled);}
  }
  function up(e){if(e.pointerId===down.pointerId)finish(e.type==="pointercancel");}
  function cancel(){finish(true);}
  function key(e){
    if(box.hidden)return;
    e.stopPropagation();e.preventDefault();
    if(e.key==="Escape")cancel();
  }
  rows.addEventListener("pointerdown",e=>{
    if(e.button!==0||!e.isPrimary)return;
    blockClick=false;
    const rect=rows.getBoundingClientRect();
    if(e.pointerType==="touch"||e.clientX>=rect.left+rows.clientWidth)return;
    cancel();
    down=e;
    x0=e.clientX-rect.left;
    y0=e.clientY-rect.top+rows.scrollTop;
    window.addEventListener("pointermove",move);
    window.addEventListener("pointerup",up);
    window.addEventListener("pointercancel",up);
    window.addEventListener("blur",cancel);
    window.addEventListener("keydown",key,true);
  });
  rows.addEventListener("click",e=>{
    if(blockClick){
      blockClick=false;e.stopImmediatePropagation();e.preventDefault();
    }else if(!e.target.closest('[role="option"]')&&e.clientX<rows.getBoundingClientRect().left+rows.clientWidth)clear();
  },true);
  return cancel;
}

// Lowercase once per listing, without attaching properties to every object.
// When narrowing, compact matching indices in place. Backspace scans all names.
function nameSearch(){
  let names,indices,last="",count=0;
  return (source,term)=>{
    if(!term){last="";return source;}
    names??=source.map(item=>item.name.toLowerCase());
    indices??=new Uint32Array(source.length);
    const narrow=last&&count<source.length&&term.startsWith(last);
    const limit=narrow?count:source.length;
    last=term;
    count=0;
    for(let i=0;i<limit;i++){
      const j=narrow?indices[i]:i;
      if(names[j].includes(term))indices[count++]=j;
    }
    if(count===source.length)return source;
    const result=new Array(count);
    for(let i=0;i<count;i++)result[i]=source[indices[i]];
    return result;
  };
}
function createExplorer(){
  let matchNames=nameSearch();
  document.addEventListener("visibilitychange",()=>{if(document.hidden)matchNames=nameSearch();});
  function resolved(f){
    const base=folder.path;
    const sep=base.includes("\\")?"\\":"/";
    return {...f,path:base+(base.endsWith(sep)?"":sep)+f.name};
  }
  function fileType(f){
    if(f.directory)return "フォルダー";
    if(archive.test(f.name))return "圧縮ファイル";
    const dot=f.name.lastIndexOf(".");
    return dot<0||dot===f.name.length-1?"ファイル":f.name.slice(dot+1).toUpperCase()+" ファイル";
  }
  const rows=$("localRows"),search=$("localSearch"),selected=new Set(),history=[];
  const names={downloads:"ダウンロード",desktop:"デスクトップ",documents:"ドキュメント",pictures:"ピクチャ",home:"ホーム"};
  const glyph={desktop:"desktop",downloads:"downloads",documents:"doc",pictures:"photo",home:"home"};
  const compare=new Intl.Collator("ja",{numeric:true,sensitivity:"base"});
  const date=new Intl.DateTimeFormat("ja-JP",{year:"numeric",month:"2-digit",day:"2-digit",hour:"2-digit",minute:"2-digit"});
  let folder,locations=[],items=[],order="name",direction=1,cursor=-1,anchor=-1,token=0,loading=false,first=-1;
  const height=44;
  function button(label,action,symbol){
    const b=document.createElement("button");
    if(symbol){const i=document.createElement("i");icon(i,symbol);b.append(i);}
    b.append(label);b.onclick=action;return b;
  }
  function address(){
    const path=folder.path,nav=$("crumbs");
    nav.title=path;nav.replaceChildren();
    const match=locations.find(([,p])=>path===p||path.startsWith(p+"\\")||path.startsWith(p+"/"));
    const base=match?match[1]:path.match(/^(?:[A-Za-z]:[\\/]|\\\\[^\\]+\\[^\\]+\\?)/)?.[0]||"";
    if(base)nav.append(button(match?names[match[0]]:base,()=>visit(base)));
    let pos=base.length;
    for(const name of path.slice(pos).split(/[\\/]/).filter(Boolean)){
      pos=path.indexOf(name,pos)+name.length;
      const target=path.slice(0,pos);
      nav.append(button(name,()=>visit(target)));
    }
    nav.scrollLeft=nav.scrollWidth;
    for(const b of $("shortcuts").children)b.setAttribute("aria-current",String(b.title===path));
    $("back").disabled=!history.length;
    $("parent").disabled=!folder.parent;
  }
  async function visit(path,back=false){
    if(!path)return;
    const id=++token, leaveArchive=screen==="browser";
    loading=true;rows.setAttribute("aria-busy","true");
    $("localCount").textContent="読み込み中…";
    try{
      const data=await invoke("folder",{path});
      if(id!==token)return;
      if(back)history.pop();
      else if(folder&&folder.path!==path)history.push(folder.path);
      folder=data;
      search.value="";address();sort(false);
      if(leaveArchive&&screen==="browser")$("archiveBack").click();
    }catch(e){
      if(id!==token)return;
      if(folder){sync();notice(String(e));}
      else {$("localMessage").textContent=String(e)+"　左の一覧から別の場所を選んでください。";$("localCount").textContent="";}
    }finally{
      if(id===token){loading=false;rows.removeAttribute("aria-busy");}
    }
  }
  function sort(keep=true){
    if(!folder)return;
    for(const b of document.querySelectorAll("[data-sort]")){
      b.dataset.direction=b.dataset.sort===order?(direction>0?"asc":"desc"):"";
      b.title=b.dataset.direction?(direction>0?"昇順":"降順"):"並べ替え";
    }
    const focused=items[cursor],start=items[anchor];
    matchNames=nameSearch();
    if(order==="type")for(const f of folder.items)f.type??=fileType(f);
    folder.items.sort((a,b)=>Number(b.directory)-Number(a.directory)||direction*(
      (["name","type"].includes(order)?compare.compare(a[order],b[order]):a[order]-b[order])||compare.compare(a.name,b.name)));
    filter(keep,focused,start);
  }
  function filter(keep=false,focused,start){
    cancelDrag();
    const term=search.value.toLowerCase();
    items=matchNames(folder?.items||[],term);
    if(!keep)selected.clear();
    anchor=keep?items.indexOf(start):-1;
    cursor=keep?items.indexOf(focused):-1;
    first=-1;rows.scrollTop=0;updatePreview();
    $("localMessage").textContent=items.length?"":term?"一致する項目がありません":"このフォルダーは空です";
    paint();
    if(cursor>=0){rows.scrollTop=Math.max(0,cursor*height-rows.clientHeight/2);paint();}
  }
  function updatePreview(){
    if(screen==="empty"||screen==="selection")preview.show(items[cursor]?resolved(items[cursor]):null);
  }
  function sync(){
    const count=selected.size;
    $("localCount").textContent=items.length.toLocaleString()+" 項目"+(count?"　"+count.toLocaleString()+" 項目を選択":"")+(folder?.skipped?"　読込不可 "+folder.skipped+" 件":"");
    $("hint").textContent=count?(screen==="selection"?"「追加」で圧縮リストに追加":"Esc で選択を解除"):screen==="selection"?"ドロップで追加":pack.items.length?"圧縮リストに "+pack.items.length+" 項目　「圧縮」で再開":"ファイルをドロップして追加";
    rows.removeAttribute("aria-activedescendant");
    for(const el of rows.querySelectorAll(".localRow")){
      const i=+el.dataset.index,checked=selected.has(items[i]);
      el.setAttribute("aria-selected",String(checked));
      el.classList.toggle("pointed",cursor===i);
      if(cursor===i)rows.setAttribute("aria-activedescendant",el.id);
    }
  }
  function selectItem(i,add,range){
    if(!add)selected.clear();
    if(range&&anchor>=0){
      for(let j=Math.min(i,anchor);j<=Math.max(i,anchor);j++)selected.add(items[j]);
    }else{
      anchor=i;
      if(!selected.delete(items[i]))selected.add(items[i]);
    }
    cursor=i;sync();updatePreview();
  }
  function open(f){
    if(!f||loading)return;
    f=resolved(f);
    if(f.directory)visit(f.path);
    else if(isArchive([f]))openArchive(f);
    else preview.openFile(f);
  }
  function row(f,i){
    const el=document.createElement("div");
    el.className="localRow localGrid";el.dataset.index=i;el.id="local-"+i;
    el.setAttribute("role","option");el.setAttribute("aria-setsize",items.length);el.setAttribute("aria-posinset",i+1);
    const label=document.createElement("span"),symbol=document.createElement("i"),name=document.createElement("span");
    FZ.fileIcon(symbol,f.name,f.directory);name.textContent=f.name;label.append(symbol,name);
    label.className="localName";el.title=f.name;
    el.append(label);
    for(const value of [f.modified?date.format(f.modified*1000):"—",f.type??fileType(f),f.directory?"":size(f.size)]){
      const col=document.createElement("span");col.textContent=value;el.append(col);
    }
    el.onclick=e=>{
      rows.focus({preventScroll:true});
      if(!e.ctrlKey&&!e.shiftKey&&label.contains(e.target)&&!f.directory&&archive.test(f.name))return open(f);
      selectItem(i,e.ctrlKey,e.shiftKey);
    };
    el.ondblclick=e=>{if(!e.ctrlKey&&!e.shiftKey)open(f);};
    el.oncontextmenu=e=>{
      e.preventDefault();
      if(!selected.has(f))selectItem(i,false,false);
      if(selected.size===1&&!f.directory&&archive.test(f.name))return archiveMenu(resolved(f),e);
      $("localOpen").hidden=selected.size!==1;
      $("localOpen").onclick=()=>{$("localMenu").hidePopover();open(f);};
      showContextMenu($("localMenu"),e);
    };
    return el;
  }
  function paint(){
    const start=Math.max(0,Math.floor(rows.scrollTop/height)-8);
    if(first===start)return;
    first=start;
    const end=Math.min(items.length,start+Math.ceil(rows.clientHeight/height)+16);
    const spacer=count=>{
      const pad=document.createElement("div");
      pad.style.height=count*height+"px";
      pad.setAttribute("aria-hidden","true");
      return pad;
    };
    rows.replaceChildren(spacer(start),...items.slice(start,end).map((f,j)=>row(f,start+j)),spacer(items.length-end));
    sync();
  }
  rows.onscroll=paint;
  new ResizeObserver(()=>{first=-1;paint();}).observe(rows);
  function selectAll(on){
    selected.clear();
    if(on)for(const f of items)selected.add(f);
    else cursor=anchor=-1;
    sync();updatePreview();
  }
  let drag;
  const cancelDrag=installMarquee(rows,height,{
    begin(e){
      drag={initial:new Set(selected),toggle:e.ctrlKey,add:e.shiftKey||e.ctrlKey,cursor,anchor};
      if(!drag.add)selected.clear();
    },
    range(first,last,backwards){
      const hi=Math.min(last,items.length-1);
      // Update just the changing edges, including rows outside the viewport.
      const change=(lo,high,inside)=>{
        for(let i=lo;i<=high;i++){
          const was=drag.add&&drag.initial.has(items[i]);
          const on=inside?!(drag.toggle&&was):was;
          if(on)selected.add(items[i]);else selected.delete(items[i]);
        }
      };
      const lo=Math.min(first,items.length);
      const {left=lo,right=lo-1}=drag;
      change(left,lo-1,false);change(hi+1,right,false);
      change(lo,left-1,true);change(right+1,hi,true);
      drag.left=lo;drag.right=hi;
      cursor=lo>hi?-1:backwards?lo:hi;
      anchor=lo>hi?-1:backwards?hi:lo;
      sync();
    },
    end(cancelled){
      if(cancelled){
        selected.clear();
        for(const item of drag.initial)selected.add(item);
        cursor=drag.cursor;anchor=drag.anchor;sync();
      }
      drag=null;updatePreview();
    },
    clear:()=>selectAll(false)
  });
  rows.onkeydown=e=>{
    if(drag||e.isComposing||e.ctrlKey&&e.key==="Enter")return;
    if(e.ctrlKey&&e.key.toLowerCase()==="a")selectAll(true);
    else if(e.key==="Escape")selectAll(false);
    else if(e.key==="Backspace")$("parent").click();
    else if(!items.length)return;
    else if(e.key==="Enter")open(items[Math.max(cursor,0)]);
    else if(e.key===" ")selectItem(Math.max(cursor,0),true,e.shiftKey);
    else if(["ArrowUp","ArrowDown","Home","End"].includes(e.key)){
      const i=e.key==="Home"?0:e.key==="End"?items.length-1:Math.max(0,Math.min(items.length-1,cursor+(e.key==="ArrowDown"?1:-1)));
      if(e.ctrlKey&&!e.shiftKey){cursor=i;sync();updatePreview();}
      else selectItem(i,e.ctrlKey,e.shiftKey);
      if(i*height<rows.scrollTop)rows.scrollTop=i*height;
      else if((i+1)*height>rows.scrollTop+rows.clientHeight)rows.scrollTop=(i+1)*height-rows.clientHeight;
      paint();
    }else return;
    e.preventDefault();
  };
  search.oninput=()=>filter();
  search.onkeydown=e=>{if(e.key==="Enter"&&!e.ctrlKey&&!e.isComposing&&items.length){rows.focus();selectItem(0,false,false);}};
  $("back").onclick=()=>visit(history.at(-1),true);
  $("parent").onclick=()=>visit(folder?.parent);
  $("refresh").onclick=()=>visit(folder?.path||locations[0]?.[1]);
  $("locationPicker").onclick=()=>choose("location");
  for(const b of document.querySelectorAll("[data-sort]"))b.onclick=()=>{
    direction=order===b.dataset.sort?-direction:1;order=b.dataset.sort;sort();
  };
  function compress(){
    if(loading)return;
    if(!selected.size){
      if(!pack.items.length)return choose("file");
      current=pack;render();return;
    }
    // Only the visible selection belongs to a direct compression command.
    compressSelection(Array.from(selected,resolved));
  }
  $("localPack").onclick=()=>{$("localMenu").hidePopover();compress();};
  function ensureFolder(){
    if(!folder&&!loading&&locations.length)return visit(locations[0][1]);
  }
  return {visit,compress,sync,ensureFolder,deselect:()=>selectAll(false),updatePreview,selection:()=>Array.from(selected,resolved),count:()=>selected.size,extract(){
    if(loading)return;
    if(!selected.size)return choose("archive");
    const file=selected.size===1&&resolved(selected.values().next().value);
    if(!file||!isArchive([file]))return notice("展開する圧縮ファイルを1つ選んでください");
    openArchive(file);configure("all");
  },async init(){
    locations=await invoke("places");
    for(const [key,path] of locations){
      const b=button(names[key],()=>visit(path),glyph[key]);b.title=path;$("shortcuts").append(b);
    }
    if(screen==="empty"||screen==="selection")await ensureFolder();
  }};
}
