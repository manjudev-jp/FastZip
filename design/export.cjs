// Build an offline copy from the exact same styles and controls as the app.
const fs = require("node:fs");
const path = require("node:path");
const read = file => fs.readFileSync(path.resolve(__dirname,file),"utf8");
const scripts=[];
const page=read("index.html")
  .replace(/<link rel="stylesheet" href="([^"]+)">/g,(_,src)=>"<style>"+read(src)+"</style>")
  .replace(/<script src="([^"]+)" defer><\/script>/g,(_,src)=>{
    scripts.push("<script>"+read(src)+"</script>");
    return "";
  })
  .replace("</body>",()=>scripts.join("\n")+"\n</body>");
const dir=path.resolve(__dirname,"../dist");
fs.mkdirSync(dir,{recursive:true});
fs.writeFileSync(path.join(dir,"FastZip-Design.html"),page);
