"use strict";
const FZ = (() => {
  const symbols = {
    home:"M3 10 12 3l9 7v10h-6v-7H9v7H3z",
    up:"M12 21V4m-7 7 7-7 7 7",
    back:"M21 12H4m7-7-7 7 7 7",
    refresh:"M20 4v6h-6M20 10a8.5 8.5 0 1 0 0 5",
    downloads:"M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4",
    desktop:"M3 4h18v13H3zM12 17v4m-5 0h10",
    inbox:"M3 11l3-7h12l3 7v9H3zM3 11h5l2 3h4l2-3h5",
    dots:"M4 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M11 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M18 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0",
    pane:"M3 4h18v16H3zM13 4v16M6 9h4m-4 4h4",
    minus:"M5 12h14",
    expand:"M4 10V4h6m4 0h6v6m0 4v6h-6m-4 0H4v-6",
    search:"M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6",
    pack:"M3 9h18v4H3zM5 13v8h14v-8M12 1v6M9 4l3 3 3-3M10 16h4",
    unpack:"M3 11h18v3H3zM5 14v7h14v-7M12 9V2M8 6l4-4 4 4M10 17h4",
    file:"M14 2.5H6a2 2 0 0 0-2 2v15a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8.5zM14 2.5v6h6",
    folder:"M2 6a2 2 0 0 1 2-2h5l3 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2zM2 10h20",
    history:"M3 4v5h5M3 9a9 9 0 1 1 0 6m9-8v5l3 2",
    help:"M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 4.6 2.5Q12 12.5 12 14m0 3h.01",
    down:"m6 9 6 6 6-6", right:"m9 6 6 6-6 6",
    reset:"M4 4v6h6M4 10a8.5 8.5 0 1 1 .8 6",
    check:"m4 12 5 5L20 6", x:"M6 6l12 12M6 18 18 6",
    plus:"M5 12h14M12 5v14",arrow:"M4 12h16m-6-6 6 6-6 6",
    settings:"M3 7h4m4 0h10M3 17h10m4 0h4M7 7a2 2 0 1 1 4 0 2 2 0 1 1-4 0M13 17a2 2 0 1 1 4 0 2 2 0 1 1-4 0",
    light:"M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5",
    dark:"M21 14A9 9 0 0 1 10 3 9 9 0 1 0 21 14Z",
    system:"M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 2v20M15 3v18M18 5v14M20.5 8v8",
    archive:"M3 8V4h18v4zM5 8v12h14V8m-9 4h4",
    warning:"M12 3 2 21h20L12 3Zm0 6v5m0 3v.1"
  };
  symbols.filePlus=symbols.file+"M9 14.5h6m-3-3v6";
  symbols.zip=symbols.file+"M9 3v2h2v2H9v2h2v2H9v2h2v2M8.5 15h3v3h-3z";
  symbols.photo="M4 3h16a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1M3 17l6-6 5 5 3-3 4 4M17 8a2 2 0 1 1-4 0 2 2 0 1 1 4 0";
  symbols.doc=symbols.file+"M8 12h8m-8 4h6";
  symbols.table=symbols.file+"M8 12h8v6H8zM8 15h8m-4-3v6";
  function fileIcon(el,name,folder){
    const ext=name.split(".").pop().toLowerCase();
    const key=folder?"folder":/^(zip|7z|gz|tgz)$/.test(ext)?"zip":
      /^(jpg|png|jpeg|gif|svg|webp|bmp|heic)$/.test(ext)?"photo":
      /^(csv|xlsx?|ods)$/.test(ext)?"table":/^(pdf|docx?|txt|md|rtf)$/.test(ext)?"doc":"file";
    el.dataset.kind=ext==="pdf" && !folder?"pdf":key;
    icon(el,key);
  }
  symbols.folderPlus=symbols.folder+"M9 15h6m-3-3v6";
  function icon(el,key) {
    el.setAttribute("aria-hidden","true");
    el.innerHTML='<svg viewBox="0 0 24 24"><path d="'+symbols[key]+'"/></svg>';
  }
  const root=document.documentElement;
  function theme(value) {
    root.dataset.theme=value;
    for(const button of document.querySelectorAll("[data-scheme]"))
      button.setAttribute("aria-pressed",String(button.dataset.scheme===value));
  }
  function select(group,active) {
    for (const b of group.querySelectorAll("button")) b.setAttribute("aria-pressed",String(b===active));
  }
  function meter(el,percent){
    el.classList.toggle("pending",percent==null);
    if(percent==null) el.removeAttribute("aria-valuenow");
    else {
      el.style.setProperty("--fraction",percent/100);
      el.setAttribute("aria-valuenow",percent);
    }
  }
  document.addEventListener("keydown",()=>root.dataset.input="keys",true);
  document.addEventListener("pointerdown",()=>root.dataset.input="pointer",true);
  document.querySelectorAll("[data-icon]").forEach(el=>icon(el,el.dataset.icon));
  document.querySelectorAll("[data-archive]").forEach(el=>el.innerHTML=archiveArt());
  return {icon,fileIcon,theme,select,meter};
})();
