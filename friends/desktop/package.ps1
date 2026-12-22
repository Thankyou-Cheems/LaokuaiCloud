[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$local=Join-Path (Split-Path (Split-Path $PSScriptRoot)) '.local'
$out=Join-Path $local 'friends08'
$prior=$env:LK_LEGACY_PROBE
Push-Location $PSScriptRoot
try {
    & ./windows/build.ps1
    New-Item -ItemType Directory -Force -Path icons|Out-Null
    & ../app-icon.ps1 -File "$PSScriptRoot/icons/icon.ico"
    npm.cmd ci --ignore-scripts --no-audit --no-fund
    npm.cmd run build
    $env:LK_LEGACY_PROBE="$out/LegacyProbe.exe"
    node windows/check.cjs
    cargo test --locked --release
    cargo build --locked --release
    $meta=cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    Copy-Item "$($meta.target_directory)/release/laokuai.exe" "$out/Laokuai.exe" -Force
    Copy-Item ./使用说明.txt $out -Force
    node notices.cjs "$out/THIRD-PARTY.txt"
    $names='Laokuai.exe','LaokuaiWindows.exe','Concentus.dll','NAudio.dll','LaokuaiDSP.dll','NAudio.txt','concentus.txt','SpeexDSP.txt','使用说明.txt','THIRD-PARTY.txt'
    $zip=Join-Path $local 'Laokuai-Friends-08-win-x64.zip'
    Compress-Archive -LiteralPath ($names|ForEach-Object {Join-Path $out $_}) -DestinationPath $zip -Force
    $hash=(Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content "$zip.sha256" "$hash  $(Split-Path $zip -Leaf)" -Encoding ascii
    & ./verify.ps1 -Zip $zip
    Write-Output "$zip $hash"
} finally {
    $env:LK_LEGACY_PROBE=$prior
    Pop-Location
}
