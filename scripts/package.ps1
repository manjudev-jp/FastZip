param([string]$Tag = '')
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')

$version = (Get-Content tauri.conf.json -Raw | ConvertFrom-Json).version
$metadata = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
if ($version -cnotmatch '^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$' -or
    $metadata.packages[0].version -cne $version -or ($Tag -and $Tag -cne "v$version")) {
    throw 'Cargo.toml, tauri.conf.json and release tag must match (vX.Y.Z).'
}
$exe = Get-Item target/release/FastZip.exe
if ($exe.VersionInfo.ProductVersion -cne $version) { throw 'Unexpected FastZip.exe version' }
$originalHash = (Get-FileHash $exe.FullName).Hash
node tests/node_modules/@tauri-apps/cli/tauri.js bundle --bundles nsis --no-binary-patching
if ($LASTEXITCODE -ne 0 -or (Get-FileHash $exe.FullName).Hash -ne $originalHash) {
    throw 'Installer build failed or modified the portable executable'
}
# Keep the portable app self-contained. The design demo and gallery live in the repo.
$readme=Get-Content README.md -Raw
$revision = if ($Tag) { $Tag } elseif ($env:GITHUB_SHA) { $env:GITHUB_SHA } else { 'main' }
$docs="https://github.com/manjudev-jp/FastZip/blob/$revision"
foreach ($match in [regex]::Matches($readme, '\((docs/screenshots/[^)]+)\)')) {
    $image=$match.Groups[1].Value
    if (!(Test-Path -LiteralPath $image -PathType Leaf)) { throw "Missing screenshot $image" }
    $readme=$readme.Replace("($image)","($docs/${image}?raw=true)")
}
$readme=$readme.Replace('(DESIGN.md)',"($docs/DESIGN.md)")
foreach ($dir in 'examples','benchmarks') {
    $readme=$readme.Replace("]($dir/","]($docs/$dir/")
}
[IO.File]::WriteAllText((Join-Path $PWD 'target/portable-readme.md'),$readme)
$files = [ordered]@{
    'FastZip.exe' = $exe.FullName
    'README.md' = 'target/portable-readme.md'
}

$out = New-Item -ItemType Directory -Force -Path target/package
$setup = Join-Path $out "FastZip-$version-win-x64-setup.exe"
Copy-Item -LiteralPath "target/release/bundle/nsis/FastZip_$($version)_x64-setup.exe" -Destination $setup -Force
$archive = Join-Path $out "FastZip-$version-win-x64.zip"
Copy-Item -LiteralPath $exe.FullName -Destination $out.FullName -Force
$stream = [IO.File]::Create($archive)
try {
    $zip = [IO.Compression.ZipArchive]::new($stream, 'Create')
    try {
        foreach ($item in $files.GetEnumerator()) {
            $source = (Get-Item -LiteralPath $item.Value).FullName
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $source, $item.Key, [IO.Compression.CompressionLevel]::SmallestSize)
        }
    } finally { $zip.Dispose() }
} finally { $stream.Dispose() }

$zip = [IO.Compression.ZipFile]::OpenRead($archive)
try {
    foreach ($item in $files.GetEnumerator()) {
        $reader = $zip.GetEntry($item.Key).Open()
        try { $hash = (Get-FileHash -InputStream $reader).Hash } finally { $reader.Dispose() }
        if ($hash -ne (Get-FileHash -LiteralPath $item.Value).Hash) { throw "Mismatch in $($item.Key)" }
    }
} finally { $zip.Dispose() }
$checksums = foreach ($file in $setup, $archive, (Join-Path $out 'FastZip.exe')) {
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($file))"
}
# The Ubuntu publisher reads this manifest with GNU sha256sum.
[IO.File]::WriteAllText((Join-Path $out 'SHA256SUMS.txt'), ($checksums -join "`n") + "`n", [Text.Encoding]::ASCII)
$checksums
