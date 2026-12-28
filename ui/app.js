"use strict";
const $ = id => document.getElementById(id);
const { icon, select, meter } = FZ;
const { core:{invoke}, event:{listen}, webview:{getCurrentWebview} } = window.__TAURI__;
const basename = path => path.split(/[\\/]/).pop();
const parent = path => path.slice(0, Math.max(path.lastIndexOf("/"),path.lastIndexOf("\\"))+1);
const archive = /\.(zip|7z|tar\.gz|tgz)$/i;
const isArchive = files => files.length===1 && !files[0].directory && archive.test(files[0].path);
const records = [];
function draft(key){
  let saved;
  try{saved=JSON.parse(localStorage.getItem(key));}catch{}
  return {key,items:[],name:"",destination:"",autoOpen:saved?.autoOpen===true,
    autoClose:saved?.autoClose===true,remember:!!saved,
    format:["zip","7z","tar.gz"].includes(saved?.format)?saved.format:"zip",
    level:[1,6,9].includes(saved?.level)?saved.level:6};
}
const pack=draft("fastzip.compress"),unpack=draft("fastzip.extract");
const preview=createPreview(),browser=createArchiveView();
let current=pack, format=pack.format, level=pack.level, screen="empty", picking=false, resultFolder="";
const extracting = () => current===unpack;
const busy = () => screen==="working";

function size(bytes){
  const n=Math.min(3,Math.floor(Math.log2(Math.max(1,bytes))/10));
  return (bytes/1024**n).toLocaleString("ja-JP",{maximumFractionDigits:n?1:0})+" "+["B","KiB","MiB","GiB"][n];
}
function dialog(title,text="",panel="message"){
  $("dialogTitle").textContent=title;
  $("message").textContent=text;
  for(const id of ["guide","message","recent","windows","stopPanel"]) $(id).hidden=id!==panel;
  if(!$("dialog").open) $("dialog").showModal();
}
const error=e=>dialog("処理を完了できませんでした",String(e));
const openFolder=path=>invoke("open_folder",{path}).catch(error);
$("toolsMenu").addEventListener("click",e=>{
  if(e.target.closest("button"))$("toolsMenu").hidePopover();
},true);
$("theme").onclick=()=>$("schemes").showPopover();
$("help").onclick=()=>dialog("FastZip の使い方","","guide");
$("close").onclick=()=>$("dialog").close();
$("history").onclick=()=>{
  if(!records.length) return dialog("今回の履歴","完了した圧縮・展開の履歴がここに表示されます。");
  $("recent").replaceChildren(...records.map(r=>
    row(r.path,r.extract?"unpack":"pack",r.when,"folder","フォルダーを開く",()=>openFolder(r.folder))));
  dialog("今回の履歴","","recent");
};
$("reveal").onclick=()=>openFolder(resultFolder);
$("viewResult").onclick=()=>add([records[0].path],true).catch(error);
$("returnArchive").onclick=()=>{render();$("archiveRows").focus();};
$("keepGoing").onclick=()=>$("dialog").close();
$("stopJob").onclick=()=>{$("dialog").close();$("cancel").click();};
let noticeTimer;
function notice(message){
  clearTimeout(noticeTimer);
  $("notice").hidden=false;
  $("notice").textContent=message;
  noticeTimer=setTimeout(()=>$("notice").hidden=true,3400);
}

async function integration(option=null,enabled=null){
  $("menu").disabled=$("candidate").disabled=true;
  try {
    const state=await invoke("integration",{option,enabled});
    $("menu").checked=state.menu;
    $("candidate").checked=state.candidate;
    $("defaultApps").disabled=!state.candidate;
  } finally {
    $("menu").disabled=$("candidate").disabled=false;
  }
}
$("integration").onclick=async()=>{
  try {await integration();dialog("Windows 連携","","windows");}
  catch(e){error(e);}
};
for(const key of ["menu","candidate"]) $(key).onchange=e=>integration(key,e.target.checked).catch(error);
$("defaultApps").onclick=()=>invoke("default_apps").catch(error);

async function applyTheme(value){
  const mode=["light","dark"].includes(value)?value:"system";
  FZ.theme(mode);
  icon($("theme").firstElementChild,mode);
  $("schemes").hidePopover();
  await invoke("set_theme",{mode});
  localStorage.setItem("fastzip.theme",mode);
}
document.querySelectorAll("[data-scheme]").forEach(b=>b.onclick=()=>applyTheme(b.dataset.scheme).catch(error));

function row(path,symbol,info,action,label,click){
  const li=document.createElement("li");
  const name=document.createElement("span");
  name.textContent=basename(path);
  name.title=path;
  const description=document.createElement("small");
  description.textContent=info;
  const button=document.createElement("button");
  button.className="icon";
  button.title=label;
  button.setAttribute("aria-label",label+" "+name.textContent);
  button.onclick=click;
  const glyph=document.createElement("i");
  icon(glyph,action);
  button.append(glyph);
  const mark=document.createElement("i");
  icon(mark,symbol);
  li.append(mark,name,description,button);
  return li;
}
function suggest(){
  const first=current.items[0];
  if(!first) return "";
  const name=basename(first.path);
  if(extracting()) return name.replace(archive,"") || "展開";
  if(current.items.length>1) return "Archive";
  return first.directory?name:name.replace(/(?!^)\.[^.]+$/,"") || "Archive";
}
function list(startAt=0){
  const items=current.items;
  const names=new Set(), conflicts=new Set();
  for(const f of items){
    const key=basename(f.path).toLowerCase();
    if(names.has(key))conflicts.add(key);
    names.add(key);
  }
  $("conflict").hidden=!conflicts.size;
  $("packStart").disabled=!!conflicts.size;
  $("count").textContent="圧縮リスト　"+items.length.toLocaleString()+" 項目";
  $("total").textContent=items.some(f=>f.directory)?"フォルダーを含む "+items.length+" 項目":
    "合計 "+size(items.reduce((sum,f)=>sum+f.size,0));
  const pageSize=100;
  let offset=0;
  $("trayPages").hidden=items.length<=pageSize;
  $("more").hidden=items.length>pageSize;
  $("prevTray").onclick=()=>showPage(offset-pageSize);
  $("nextTray").onclick=()=>showPage(offset+pageSize);
  function showPage(start){
    offset=Math.max(0,Math.min(start,Math.floor((items.length-1)/pageSize)*pageSize));
    const end=Math.min(items.length,offset+pageSize);
    $("prevTray").disabled=offset===0;
    $("nextTray").disabled=end===items.length;
    $("pageRange").textContent=(offset+1)+"–"+end;
    $("list").replaceChildren(...items.slice(offset,end).map(makeItem));
    $("list").scrollTop=0;
  }
  showPage(startAt);
  function makeItem(f,i){
    const li=row(f.path,f.directory?"folder":isArchive([f])?"archive":"file",
      f.directory?"フォルダー":size(f.size),"x","一覧から外す",()=>{
        items.splice(offset+i,1);
        if(!items.length) current.name="";
        if(items.length)list(offset);
        else render();
      });
    FZ.fileIcon(li.firstChild,basename(f.path),f.directory);
    const label=li.querySelector("span"),name=document.createElement(f.directory?"div":"button");
    name.className="sourceName";
    const title=document.createElement("strong"),dir=document.createElement("small");
    title.textContent=basename(f.path);
    dir.textContent=parent(f.path);
    name.append(title,dir);
    name.title=f.path;
    if(conflicts.has(title.textContent.toLowerCase()))li.classList.add("duplicate");
    label.replaceWith(name);
    if(!f.directory)name.onclick=()=>preview.openFile(f);
    if(isArchive([f])){
      name.classList.add("can-open");
      name.title="圧縮ファイルの中身を表示　"+f.path;
      name.onclick=()=>openArchive(f);
      li.oncontextmenu=e=>{
        e.preventDefault();
        archiveMenu(f,e);
      };
    }
    return li;
  }
}
function archiveMenu(f,e){
  const menu=$("archiveMenu");
  $("showArchive").onclick=()=>{menu.hidePopover();openArchive(f);};
  $("chooseExtract").onclick=()=>{
    menu.hidePopover();openArchive(f);configure("all");
  };
  $("extractArchive").onclick=()=>{
    menu.hidePopover();
    if(busy() || picking) return;
    browser.reset();
    current=unpack;
    current.items=[f];
    current.name="";
    current.destination="";
    screen="browser";
    start("quick");
  };
  showContextMenu(menu,e);
}
function openArchive(file){
  browser.reset();
  current=unpack;
  current.items=[file];
  current.name="";
  render();
}
function pose(drag=false){
  $("stage").dataset.pose=drag?"ready":extracting()?"open":"rest";
  $("drop").hidden=!drag;
}
function settings(){
  const ext=extracting();
  const {destination,items,name,autoOpen}=current;
  $("optionsTitle").textContent=ext?"展開設定":`圧縮設定　${current.direct?"選択中":"リスト"} ${items.length.toLocaleString()} 項目`;
  $("compression").hidden=ext;
  $("explain").hidden=!ext;
  $("nameLabel").textContent=ext?"フォルダー名":"ファイル名";
  $("name").setCustomValidity("");
  $("name").value=name || suggest();
  $("suffix").textContent=ext?"":"."+format;
  $("destLabel").textContent=ext?"展開先":"保存先";
  $("destination").querySelector("span").textContent=destination || (items.length?parent(items[0].path):"元のファイルと同じ場所");
  $("destination").title=destination || (items.length?parent(items[0].path):"保存先を変更");
  $("reset").hidden=!destination;
  $("autoOpen").checked=autoOpen;
  $("autoClose").checked=current.autoClose;
  $("remember").checked=current.remember;
  $("rememberHelp").textContent=(ext?"展開時の完了動作":"圧縮形式・レベルと完了動作")+"を保存します。保存先や名前は保存しません。";
  select($("formats"),document.querySelector('[data-format="'+format+'"]'));
  select($("level"),document.querySelector('[data-level="'+level+'"]'));
}
let previousOptions=null;
function configure(scope="normal"){
  if(picking||busy()||document.querySelector("dialog[open]"))return;
  if(!current.direct&&screen!=="browser"&&screen!=="selection")return;
  if(extracting() ? !browser.canConfigure() : !current.direct&&$("packStart").disabled)return;
  previousOptions={name:current.name,destination:current.destination,autoOpen:current.autoOpen,autoClose:current.autoClose,remember:current.remember,format,level};
  settings();
  $("scopeSetting").hidden=!extracting();
  $("applyOutput").textContent=extracting()?"展開する":"圧縮する";
  if(extracting())browser.scope(scope);
  $("finishOptions").open=current.autoClose||current.autoOpen||current.remember;
  $("outputDialog").showModal();
}
function discardOptions(){
  if(!previousOptions)return;
  const {format:oldFormat,level:oldLevel,...draft}=previousOptions;
  Object.assign(current,draft);
  if(current.direct)current=pack;
  format=oldFormat;level=oldLevel;previousOptions=null;
  $("outputDialog").close();
}
$("dismissOutput").onclick=discardOptions;
$("outputDialog").oncancel=discardOptions;
$("applyOutput").onclick=()=>{
  if(!$("outputDialog").open||picking||$("applyOutput").disabled)return;
  const input=$("name"),name=outputName();
  const device=/^(?:con|prn|aux|nul|conin\$|conout\$|(?:com|lpt)[0-9¹²³])$/i;
  const invalid=!name||/[<>:"/\\|?*\p{Cc}]|[. ]$/u.test(name)||device.test(name.split(".")[0].trimEnd());
  input.setCustomValidity(invalid?"Windows で使える名前を入力してください。記号や末尾のピリオド、予約名は使えません。":"");
  if(!input.reportValidity())return;
  const scope=extracting()?$("scope").value:"normal";
  try{
    const {autoOpen,autoClose,remember,key}=current;
    if(remember)localStorage.setItem(key,JSON.stringify(extracting()?{autoOpen,autoClose}:{autoOpen,autoClose,format,level}));
    else localStorage.removeItem(key);
  }catch{return error("設定を保存できませんでした。");}
  previousOptions=null;
  $("outputDialog").close();
  start(scope);
};
const explorer=createExplorer();
function render(next=current.items.length?(extracting()?"browser":"selection"):"empty"){
  if(next==="empty")current=pack;
  if(screen==="browser"&&next!=="browser"){
    if(next==="working")browser.leave();
    else browser.reset();
  }
  $("archiveMenu").hidePopover();
  $("entryMenu").hidePopover();
  screen=next;
  const inside=screen==="browser", local=screen==="empty"||screen==="selection";
  $("closeArchive").hidden=$("archiveAddress").hidden=!inside;
  for(const id of ["selection","browser","working","done"]) $(id).hidden=screen!==id;
  $("empty").hidden=!inside&&!local;
  $("localFiles").hidden=$("localStatus").hidden=$("back").parentElement.hidden=!local;
  document.body.dataset.screen=screen;
  $("home").disabled=$("pack").disabled=$("addMenuButton").disabled=busy();
  $("previewToggle").disabled=!inside&&!local;
  $("unpack").disabled=busy()||inside;
  $("pack").title="選択した項目を圧縮（未選択なら圧縮リストを使用）";
  if(local){explorer.ensureFolder();explorer.sync();preview.visible(true);explorer.updatePreview();}
  else if(!inside)preview.hide();
  $("applyOutput").disabled=false;
  pose();
  if(screen==="selection")list();
  else {
    $("list").replaceChildren();
    $("prevTray").onclick=$("nextTray").onclick=null;
  }
  if(screen==="browser") browser.show(current.items[0].path).catch(error);
}
$("name").oninput=()=>{$("name").setCustomValidity("");current.name=$("name").value;};
$("name").onkeydown=e=>{
  if(e.key==="Enter"&&!e.isComposing&&!e.repeat){
    e.preventDefault();
    $("applyOutput").click();
  }
};
for(const id of ["autoOpen","autoClose","remember"])$(id).onchange=()=>current[id]=$(id).checked;
function clear(){
  if(extracting()) browser.reset();
  current.items=[];
  current.name="";
  render();
}
$("clear").onclick=clear;
$("again").onclick=()=>choose("file",true);
$("closeArchive").onclick=clear;
$("other").onclick=()=>choose("archive");
$("defaults").onclick=()=>{
  if(!extracting()) {format="zip"; level=6;}
  current.name="";
  current.destination="";
  current.autoOpen=current.autoClose=current.remember=false;
  settings();
};
// A direct command borrows preferences, never the contents of the tray.
function compressSelection(items){
  if(busy()||picking||document.querySelector("dialog[open]"))return;
  current={...pack,items,name:"",direct:true};
  configure();
}
$("home").onclick=()=>{
  if(busy()||picking)return;
  current=pack;render("empty");
  if(!$("localRows").hasAttribute("aria-busy"))$("refresh").click();
};
$("pack").onclick=()=>{
  if(busy()||picking)return;
  if(screen==="empty"||screen==="selection"){
    if(screen==="selection"&&!explorer.count())return $("packStart").click();
    return explorer.compress();
  }
  if(!pack.items.length)return choose("file");
  current=pack;render();
};
$("unpack").onclick=()=>{
  if(screen==="empty"||screen==="selection")explorer.extract();
  else if(screen==="browser")configure();
  else choose("archive");
};
for(const b of $("level").children) b.onclick=()=>{
  level=Number(b.dataset.level);
  select($("level"),b);
};
for(const b of $("formats").children) b.onclick=()=>{
  format=b.dataset.format;
  settings();
};

async function add(paths,auto=false,quick=false,target=current){
  if(!paths.length) return;
  const fresh=await invoke("inspect",{paths});
  if(!fresh.length || busy()) return;
  const single=isArchive(fresh);
  if(auto)target=single?unpack:pack;
  if(target===unpack) {
    if(!single) return dialog("圧縮ファイルを選択してください","ZIP、7z、tar.gz の圧縮ファイルを1つ選んでください。");
    current=target;
    browser.reset();
    if(current.items.length) current.name="";
    current.items=fresh;
  } else {
    current=target;
    const unique=new Map(current.items.map(f=>[f.path.toLowerCase(),f]));
    fresh.forEach(f=>unique.set(f.path.toLowerCase(),f));
    current.items=[...unique.values()];
    explorer.deselect();
  }
  if(quick){
    screen=extracting()?"browser":"selection";
    return start("quick");
  }
  render();
}
async function choose(kind,auto=false){
  if(busy() || picking) return;
  picking=true;
  try {
    const paths=await invoke("choose",{kind});
    if(!paths.length) return;
    if(kind==="location")return explorer.visit(paths[0]);
    if(kind==="destination"){
      current.destination=paths[0];
      settings();
    } else await add(paths,auto,false,kind==="archive"?unpack:pack);
  } catch(e) {error(e);} finally {picking=false;}
}
$("archiveBack").onclick=()=>{current=pack;render();$("localRows").focus();};
$("files").onclick=()=>choose("file");
$("folders").onclick=()=>choose("folder");
$("addMenu").onclick=e=>{if(e.target.closest("button"))$("addMenu").hidePopover();};
$("addMenuButton").onclick=()=>{
  $("addMenu").style.left=$("addMenuButton").getBoundingClientRect().left+"px";
  $("addSelected").disabled=screen==="browser"||!explorer.count()||screen==="done";
};
$("addSelected").onclick=()=>{
  const selected=explorer.selection();
  if(!selected.length)return;
  add(selected.map(f=>f.path),false,false,pack).catch(error);
};
$("destination").onclick=()=>choose("destination");
$("reset").onclick=()=>{current.destination="";settings();};

function progress(p){
  if(!busy()) return;
  $("current").textContent=p.name;
  const pct=p.total?Math.min(99,Math.floor(p.bytes/p.total*100)):null;
  meter($("bar"),pct);
  $("stat").textContent=p.items.toLocaleString()+" 項目　"+size(p.bytes)+(pct===null?"":" / "+size(p.total)+"　"+pct+"%");
}

function outputName(){
  const name=current.name.trim()||suggest();
  return !extracting()&&name.toLowerCase().endsWith("."+format)?name.slice(0,-1-format.length):name;
}
async function start(scope="normal"){
  if((!current.direct&&screen!=="selection" && screen!=="browser") || picking || document.querySelector("dialog[open]")) return;
  if(!current.direct&&scope==="normal"&&(extracting()?$("unpack").disabled:$("packStart").disabled))return;
  const ext=extracting();
  const selected=ext&&scope==="normal"?browser.selected():null;
  if(ext&&!selected)browser.reset();
  const name=outputName();
  if(!name) { $("name").focus(); return; }
  const job={inputs:current.items.map(f=>f.path),directory:current.destination||parent(current.items[0].path),
    name,format:ext?null:format,level};
  $("cancel").disabled=false;
  $("state").textContent=ext?"展開しています":"圧縮しています";
  $("announce").textContent=$("state").textContent;
  icon($("working").querySelector("i"),ext?"unpack":"pack");
  render("working");
  progress({name:"準備中…",items:0,bytes:0,total:0});
  try {
    const started=performance.now();
    const result=await invoke("process",{job,selected});
    const elapsed=performance.now()-started;
    if(ext&&selected)browser.clear();
    else if(ext)browser.reset();
    $("returnArchive").hidden=!selected;
    $("viewResult").hidden=ext;
    resultFolder=ext?result.path:parent(result.path);
    records.unshift({path:result.path,extract:ext,folder:resultFolder,when:new Date().toLocaleTimeString("ja-JP")});
    records.length=Math.min(records.length,50);
    $("success").textContent=ext?"展開が完了しました":"圧縮が完了しました";
    $("result").textContent=basename(result.path);
    $("result").title=result.path;
    $("resultPath").textContent=result.path;
    const from=ext?result.packed:result.bytes;
    const to=ext?result.bytes:result.packed;
    const amounts=selected?size(to):size(from)+" → "+size(to);
    const duration=elapsed<1000?Math.ceil(elapsed)+" ms":(elapsed/1000).toFixed(2)+" 秒";
    $("details").textContent=result.items.toLocaleString()+" 項目　"+amounts+"　"+duration;
    if(current.direct){
      const {autoOpen,autoClose,remember,destination}=current;
      Object.assign(pack,{autoOpen,autoClose,remember,destination});
      current=pack;
      explorer.deselect();
    }else if(!selected){current.items=[];current.name="";}
    render("done");
    const {autoOpen,autoClose}=current;
    if(!current.remember)current.autoOpen=current.autoClose=false;
    try{
      if(autoOpen)await invoke("open_folder",{path:resultFolder});
      if(autoClose&&screen==="done"&&!$("cancel").disabled)await invoke("close_after_success");
    }catch(e){dialog("完了後の操作に失敗しました",String(e));}
  } catch(e) {
    if(current.direct)current=pack;
    render();
    if(e!=="cancelled")error(e);
    else notice("処理をキャンセルしました");
  } finally {
    if(!$("stopPanel").hidden&&$("dialog").open)$("dialog").close();
    $("announce").textContent="";
  }
}
$("packStart").onclick=()=>configure();
$("cancel").onclick=()=>{
  $("cancel").disabled=true;
  $("state").textContent="キャンセルしています";
  invoke("cancel").catch(error);
};
document.addEventListener("keydown",e=>{
  if(e.defaultPrevented || busy() || e.isComposing || document.querySelector("dialog[open],:popover-open"))return;
  if((screen==="empty"||screen==="selection")&&e.key==="F5"){e.preventDefault();$("refresh").click();return;}
  if(!e.ctrlKey)return;
  if((screen==="empty"||screen==="selection")&&e.key.toLowerCase()==="f"){e.preventDefault();$("localSearch").focus();return;}
  if(e.key.toLowerCase()==="o"){ e.preventDefault(); choose("file",true); }
  if(e.key==="Enter"&&["empty","selection","browser"].includes(screen)){
    e.preventDefault();
    $(screen==="browser"||explorer.count()===1&&isArchive(explorer.selection())?"unpack":"pack").click();
  }
});
render();
applyTheme(localStorage.getItem("fastzip.theme")).catch(error);
document.addEventListener("visibilitychange",()=>{
  invoke("background_memory",{hidden:document.hidden}).catch(()=>{});
});
async function init(){
  await listen("progress",e=>progress(e.payload));
  await listen("busy-close",()=>{if(busy())dialog("処理中です","","stopPanel");});
  await getCurrentWebview().onDragDropEvent(({payload:p})=>{
    if(busy() || picking || document.querySelector("dialog[open]")) { pose(); return; }
    if(p.type==="over") return;
    document.documentElement.dataset.input="pointer";
    pose(p.type==="enter");
    if(p.type==="drop") add(p.paths,screen==="done"||screen==="empty"||current===pack&&!pack.items.length).catch(error);
  });
  const [action,paths]=await invoke("launch");
  if(action==="extract" || action==="extract-to" || action==="open") current=unpack;
  if(action==="zip"){format="zip";level=1;}
  try{
    await add(paths,action==="auto",action==="extract" || action==="zip");
  }finally{explorer.init().catch(error);}
  if(action==="pack"||action==="extract-to")configure("all");
}
init().catch(error);
