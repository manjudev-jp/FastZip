$ErrorActionPreference="Stop"
Set-Location (Join-Path $PSScriptRoot '..')
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Desktop {
[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int SendMessageW(IntPtr h,int m,IntPtr w,System.Text.StringBuilder s);
[DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
[DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h,int m,IntPtr w,IntPtr l);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int SendMessageW(IntPtr h,int m,IntPtr w,string s);
[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,int m,IntPtr w,IntPtr l);
[DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr h);
[DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr h);
}
'@
$null=[Desktop]::SetThreadDpiAwarenessContext(-4)
function Invoke-Click($ctrl,$x,$y){
 $pos=[int](65536*$y+$x)
 $null=[Desktop]::PostMessageW($ctrl,513,1,$pos)
 $null=[Desktop]::PostMessageW($ctrl,514,0,$pos)
 Start-Sleep -Milliseconds 350
}
function Invoke-Action($id){$null=[Desktop]::PostMessageW($hw,273,$id,0);Start-Sleep -Milliseconds 320}
function Assert-ControlText($window,$id,$expected){
 $label=[Text.StringBuilder]::new(128)
 $null=[Desktop]::SendMessageW([Desktop]::GetDlgItem($window,$id),13,[IntPtr]128,$label)
 if($label.ToString() -ne $expected){throw "Control $id expected '$expected', got '$label'"}
}
$folder=Join-Path $PWD ("target\ui-" + [guid]::NewGuid() + "\ダウンロード")
$null=New-Item -Path $folder -ItemType Directory -Force
foreach($s in "プロジェクト資料","写真","原稿"){$null=New-Item -Path (Join-Path $folder $s) -ItemType Directory -Force}
foreach($s in "会議メモ.txt","スケジュール.csv","デザイン案.pdf","製品カタログ.pdf","予算.xlsx","企画書.docx","見積書.pdf","議事録.txt","発注リスト.csv","発表資料.pptx"){"春の展示会　打ち合わせメモ`r`n`r`n4月15日　10:00 – 11:00`r`n`r`n・ポスターの印刷部数を確認`r`n・会場レイアウトの最終確認`r`n・設営用の備品をリストに追加" | Set-Content -LiteralPath (Join-Path $folder $s)}
Copy-Item icons/icon.ico (Join-Path $folder "ロゴ.ico") -Force
Compress-Archive -Path "$folder\*.txt","$folder\*.ico","$folder\*.pdf","$folder\*.csv","$folder\*.xlsx" -DestinationPath "$folder\配布資料.zip" -Force
$app=Start-Process -FilePath (Resolve-Path 'target/release/FastZip.exe') -WindowStyle Hidden -ArgumentList "--folder `"$folder`"" -PassThru
try{
 for($i=0;$i -lt 100 -and $app.MainWindowHandle -eq [IntPtr]::Zero -and !$app.HasExited;$i++){ Start-Sleep -Milliseconds 100; $app.Refresh() }
 $app.Refresh()
 Start-Sleep -Milliseconds 700
 $app.Refresh()
 $hw=$app.MainWindowHandle
 if($hw -eq [IntPtr]::Zero){throw "FastZip startup failed $($app.ExitCode)"}
 $lv=[Desktop]::GetDlgItem($hw,22)
 $find=[Desktop]::GetDlgItem($hw,36)
 function Get-Count { [Desktop]::SendMessageW($lv,4100,[IntPtr]0,[IntPtr]0).ToInt32() }
 Write-Host "Native window $hw list $lv initial count $(Get-Count)"
 function Wait-Count($count){
   Write-Host "Checking $count items"
   for($i=0;$i -lt 50;$i++){if((Get-Count) -eq $count){return};Start-Sleep -Milliseconds 100}
   throw "Expected $count items, got $(Get-Count)"
 }
 if($lv -eq [IntPtr]::Zero -or $find -eq [IntPtr]::Zero){throw 'Native list or search control missing'}
 Wait-Count 15
 if(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($app.Id) AND Name='msedgewebview2.exe'"){ throw 'Unexpected browser process' }
function Invoke-Selection {
 $null=[Desktop]::PostMessageW($lv,513,1,([int](65536*42+268)))
 foreach($y in 55,72,87,96,109,127){ $null=[Desktop]::PostMessageW($lv,512,1,([int](65536*$y+77)));Start-Sleep -Milliseconds 45}
 $null=[Desktop]::PostMessageW($lv,514,0,([int](65536*127+77)))
 Start-Sleep -Milliseconds 250
 "selected "+[Desktop]::SendMessageW($lv,4146,[IntPtr]0,[IntPtr]0)
}
Invoke-Selection
if([Desktop]::SendMessageW($lv,4146,[IntPtr]0,[IntPtr]0).ToInt32() -lt 2){throw 'Drag did not select multiple items'}
Invoke-Action 17
Invoke-Action 18
$null=[Desktop]::SendMessageW($find,12,[IntPtr]0,"no-matches")
Wait-Count 0
$null=[Desktop]::SendMessageW($find,12,[IntPtr]0,"")
Wait-Count 15
$null=[Desktop]::SendMessageW($find,12,[IntPtr]0,"資料.ZiP")
Wait-Count 1
Invoke-Click $lv 70 14
Wait-Count 9
Assert-ControlText $hw 16 'すべて展開'
$null=[Desktop]::SendMessageW($find,12,[IntPtr]0,".TxT")
Wait-Count 2
$null=[Desktop]::SendMessageW($find,12,[IntPtr]0,"会議")
Wait-Count 1
Invoke-Click $lv 74 14
$null=[Desktop]::SendMessageW($find,12,[IntPtr]0,"no-matches")
Wait-Count 0
Assert-ControlText $hw 16 '選択を展開'
Invoke-Action 16
$dlg=[Desktop]::GetLastActivePopup($hw)
if($dlg -eq [IntPtr]::Zero -or $dlg -eq $hw -or [Desktop]::GetDlgItem($dlg,203) -eq [IntPtr]::Zero){throw 'Extraction dialog missing'}
Assert-ControlText $dlg 1 '選択を展開'
Assert-ControlText $dlg 215 '選択した 1 項目'
Assert-ControlText $dlg 211 'すべての項目'
foreach($expected in 'すべて展開','選択を展開'){
 $radio=if($expected -eq 'すべて展開'){211}else{215}
 $null=[Desktop]::SendMessageW([Desktop]::GetDlgItem($dlg,$radio),245,[IntPtr]0,[IntPtr]0)
 Assert-ControlText $dlg 1 $expected
 foreach($id in 211,215){
   $checked=[Desktop]::SendMessageW([Desktop]::GetDlgItem($dlg,$id),240,[IntPtr]0,[IntPtr]0).ToInt32()
   if($checked -ne [int]($id -eq $radio)){throw "Incorrect extraction scope for radio $id"}
 }
}
$null=[Desktop]::PostMessageW($dlg,273,2,0)
Start-Sleep -Milliseconds 300
Invoke-Action 10
Wait-Count 15
"FastZip native UI passed"
 }finally{if(!$app.HasExited){$null=$app.CloseMainWindow();if(!$app.WaitForExit(2500)){$app.Kill()}}}

function Invoke-QuickJob($verb,$source,$out) {
 $proc=Start-Process -FilePath (Resolve-Path 'target/release/FastZip.exe') -WindowStyle Hidden -ArgumentList "$verb `"$source`"" -PassThru
 try{
   for($i=0;$i -lt 120 -and !(Test-Path -LiteralPath $out);$i++){Start-Sleep -Milliseconds 100}
   if(!(Test-Path -LiteralPath $out)){throw "$verb did not produce output"}
 }finally{if(!$proc.HasExited){$null=$proc.CloseMainWindow();if(!$proc.WaitForExit(2500)){$proc.Kill()}}}
}
$inputFile=Join-Path $folder '会議メモ.txt'
$zip=Join-Path $folder '会議メモ.zip'
$result=Join-Path $folder '会議メモ\会議メモ.txt'
Invoke-QuickJob '--zip' $inputFile $zip
Invoke-QuickJob '--extract' $zip $result
if((Get-FileHash -LiteralPath $inputFile).Hash -ne (Get-FileHash -LiteralPath $result).Hash){throw 'Roundtrip mismatch'}
"Compression and extraction passed"
