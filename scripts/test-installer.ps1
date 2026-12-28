$ErrorActionPreference = 'Stop'
if ($env:RUNNER_KIND -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows' -or $env:GITHUB_ACTIONS -ne 'true') {
    throw 'Run only on a disposable GitHub-hosted Windows runner'
}
Set-Location (Join-Path $PSScriptRoot '..')
$version = (Get-Content tauri.conf.json -Raw | ConvertFrom-Json).version
$setup = Get-Item "target/package/FastZip-$version-win-x64-setup.exe"
$dir = Join-Path $env:LOCALAPPDATA FastZip
$exe = Join-Path $dir FastZip.exe
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\FastZip'
$verbs = 'HKCU:\Software\Classes\SystemFileAssociations\.zip\shell\FastZip'
if ((Test-Path $dir) -or (Test-Path $key) -or (Test-Path "$verbs.*")) {
    throw 'FastZip already registered on runner'
}
function Invoke-SilentSetup([string]$Path) {
    $process = Start-Process -FilePath $Path -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "Setup failed with exit code $($process.ExitCode)" }
}

Invoke-SilentSetup $setup.FullName
if ((Get-ItemPropertyValue $key DisplayVersion) -ne $version -or
    (Get-FileHash $exe).Hash -ne (Get-FileHash target/package/FastZip.exe).Hash) {
    throw 'Installed version or executable mismatch'
}
if (Test-Path "$verbs.*") { throw 'Unexpected shell integration' }
$app = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
if ($app.WaitForExit(5000)) { throw "FastZip exited during startup ($($app.ExitCode))" }
if (!$app.CloseMainWindow() -or !$app.WaitForExit(8000)) {
    $app.Kill()
    $app.WaitForExit()
}

# Simulate one verb for the installed app and one for a portable copy.
foreach ($action in 'open', 'extract') {
    $path = if ($action -eq 'open') { $exe } else { (Get-Item target/package/FastZip.exe).FullName }
    New-Item -Path "$verbs.$action\command" -Force | Out-Null
    New-ItemProperty -Path "$verbs.$action" -Name FastZipOwner -Value 'jp.fastzip.desktop' | Out-Null
    Set-Item -LiteralPath "$verbs.$action\command" -Value ('"{0}" --{1} "%1"' -f $path, $action)
}
$cascade = 'HKCU:\Software\Classes\Directory\shell\FastZip'
if (Test-Path -LiteralPath $cascade) { throw 'Unexpected FastZip menu' }
New-Item -Path "$cascade\shell\1.zip\command" -Force | Out-Null
New-ItemProperty -Path $cascade -Name FastZipOwner -Value 'jp.fastzip.desktop' | Out-Null
New-ItemProperty -Path $cascade -Name FastZipExe -Value $exe | Out-Null
Invoke-SilentSetup (Join-Path $dir uninstall.exe)
if (Test-Path -LiteralPath $cascade) { throw 'Cascade was not removed' }
if ((Test-Path $exe) -or (Test-Path $key) -or (Test-Path "$verbs.open") -or
    !(Test-Path "$verbs.extract\command")) { throw 'Incorrect uninstall cleanup' }
