"use strict";
function createExplorer(){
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
      for(const f of data.items){
        f.name=basename(f.path);
        const ext=f.name.match(/\.([^.]+)$/)?.[1];
        f.type=f.directory?"フォルダー":archive.test(f.name)?"圧縮ファイル":ext?ext.toUpperCase()+" ファイル":"ファイル";
      }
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
    folder.items.sort((a,b)=>Number(b.directory)-Number(a.directory)||direction*(
      (["name","type"].includes(order)?compare.compare(a[order],b[order]):a[order]-b[order])||compare.compare(a.name,b.name)));
    filter(keep);
  }
  function filter(keep=false){
    const focused=items[cursor],start=items[anchor];
    const term=search.value.toLowerCase();
    items=(folder?.items||[]).filter(f=>!term||f.name.toLowerCase().includes(term));
    if(!keep)selected.clear();
    anchor=keep?items.indexOf(start):-1;
    cursor=keep?items.indexOf(focused):-1;
    first=-1;rows.scrollTop=0;updatePreview();
    $("localMessage").textContent=items.length?"":term?"一致する項目がありません":"このフォルダーは空です";
    paint();
    if(cursor>=0){rows.scrollTop=Math.max(0,cursor*height-rows.clientHeight/2);paint();}
  }
  function updatePreview(){
    if(screen==="empty"||screen==="selection")preview.show(items[cursor]||null);
  }
  function sync(){
    const count=selected.size;
    $("localAll").disabled=!items.length;
    $("localAll").checked=!!count&&count===items.length;
    $("localAll").indeterminate=!!count&&count<items.length;
    $("localCount").textContent=items.length.toLocaleString()+" 項目"+(count?"　"+count.toLocaleString()+" 項目を選択":"")+(folder?.skipped?"　読込不可 "+folder.skipped+" 件":"");
    $("hint").textContent=count?(screen==="selection"?"「追加」で圧縮リストに追加":"Esc で選択を解除"):screen==="selection"?"ドロップで追加":pack.items.length?"圧縮リストに "+pack.items.length+" 項目　「圧縮」で再開":"ファイルをドロップして追加";
    rows.removeAttribute("aria-activedescendant");
    for(const el of rows.querySelectorAll(".localRow")){
      const i=+el.dataset.index,checked=selected.has(items[i]);
      el.setAttribute("aria-selected",String(checked));el.firstChild.checked=checked;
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
    if(f.directory)visit(f.path);
    else if(isArchive([f]))openArchive(f);
    else preview.openFile(f);
  }
  function row(f,i){
    const el=document.createElement("div");
    el.className="localRow localGrid";el.dataset.index=i;el.id="local-"+i;
    el.setAttribute("role","option");el.setAttribute("aria-setsize",items.length);el.setAttribute("aria-posinset",i+1);
    const check=document.createElement("input");check.type="checkbox";check.tabIndex=-1;check.setAttribute("aria-label",f.name+" を選択");
    const label=document.createElement("span"),symbol=document.createElement("i"),name=document.createElement("span");
    FZ.fileIcon(symbol,f.name,f.directory);name.textContent=f.name;label.append(symbol,name);
    label.className="localName";el.title=f.name;
    el.append(check,label);
    for(const value of [f.modified?date.format(f.modified*1000):"—",f.type,f.directory?"":size(f.size)]){
      const col=document.createElement("span");col.textContent=value;el.append(col);
    }
    el.onclick=e=>{
      rows.focus({preventScroll:true});
      if(e.target!==check&&!e.ctrlKey&&!e.shiftKey&&label.contains(e.target)&&isArchive([f]))return open(f);
      selectItem(i,e.ctrlKey||e.target===check,e.shiftKey);
    };
    el.ondblclick=e=>{if(e.target!==check)open(f);};
    el.oncontextmenu=e=>{
      e.preventDefault();
      if(!selected.has(f))selectItem(i,false,false);
      if(selected.size===1&&isArchive([f]))return archiveMenu(f,e);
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
    selected.clear();if(on)for(const f of items)selected.add(f);else cursor=-1;sync();updatePreview();
  }
  $("localAll").onchange=e=>selectAll(e.target.checked);
  rows.onkeydown=e=>{
    if(e.isComposing||e.ctrlKey&&e.key==="Enter")return;
    if(e.ctrlKey&&e.key.toLowerCase()==="a")selectAll(true);
    else if(e.key==="Escape")selectAll(false);
    else if(e.key==="Backspace")$("parent").click();
    else if(!items.length)return;
    else if(e.key==="Enter")open(items[Math.max(cursor,0)]);
    else if(e.key===" ")selectItem(Math.max(cursor,0),true,e.shiftKey);
    else if(["ArrowUp","ArrowDown","Home","End"].includes(e.key)){
      const i=e.key==="Home"?0:e.key==="End"?items.length-1:Math.max(0,Math.min(items.length-1,cursor+(e.key==="ArrowDown"?1:-1)));
      selectItem(i,false,e.shiftKey);
      if(i*height<rows.scrollTop)rows.scrollTop=i*height;
      else if((i+1)*height>rows.scrollTop+rows.clientHeight)rows.scrollTop=(i+1)*height-rows.clientHeight;
      paint();
    }else return;
    e.preventDefault();
  };
  search.oninput=()=>filter();
  search.onkeydown=e=>{if(e.key==="Enter"&&!e.isComposing&&items.length){rows.focus();selectItem(0,false,false);}};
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
    pack.items=[...selected];pack.name="";
    selectAll(false);current=pack;render();configure();
  }
  $("localPack").onclick=()=>{$("localMenu").hidePopover();compress();};
  return {visit,compress,sync,deselect:()=>selectAll(false),updatePreview,selection:()=>[...selected],extract(){
    if(loading)return;
    if(!selected.size)return choose("archive");
    if(!isArchive([...selected]))return notice("展開する圧縮ファイルを1つ選んでください");
    openArchive([...selected][0]);configure("all");
  },async init(){
    locations=await invoke("places");
    for(const [key,path] of locations){
      const b=button(names[key],()=>visit(path),glyph[key]);b.title=path;$("shortcuts").append(b);
    }
    if(locations.length)await visit(locations[0][1]);
  }};
}
