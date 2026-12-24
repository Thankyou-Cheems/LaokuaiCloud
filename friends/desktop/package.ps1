[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$local=Join-Path (Split-Path (Split-Path $PSScriptRoot)) '.local'
$out=Join-Path $local 'friends11'
$prior=$env:LK_TEST_BINARY
Push-Location $PSScriptRoot
try {
    New-Item -ItemType Directory -Force -Path $out|Out-Null
    pwsh -NoProfile -File ../et/build.ps1 -Destination $out
    & ../speex.ps1 -Destination $out
    New-Item -ItemType Directory -Force -Path icons|Out-Null
    & ../app-icon.ps1 -File "$PSScriptRoot/icons/icon.ico"
    npm.cmd ci --ignore-scripts --no-audit --no-fund
    npm.cmd run build
    node ../control/test.cjs
    cargo build --locked --release
    $meta=cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    Copy-Item "$($meta.target_directory)/release/laokuai.exe" "$out/Laokuai.exe" -Force
    $env:LK_TEST_BINARY="$out/Laokuai.exe"
    cargo test --locked --release
    Copy-Item ./使用说明.txt $out -Force
    node notices.cjs "$out/THIRD-PARTY.txt"
    $names='Laokuai.exe','Wintun.txt','EasyTier-dependencies.txt','GPL-3.0.txt','LGPL-3.0.txt','SpeexDSP.txt','使用说明.txt','THIRD-PARTY.txt'
    $zip=Join-Path $local 'Laokuai-Friends-11-win-x64.zip'
    Compress-Archive -LiteralPath ($names|ForEach-Object {Join-Path $out $_}) -DestinationPath $zip -Force
    $hash=(Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content "$zip.sha256" "$hash  $(Split-Path $zip -Leaf)" -Encoding ascii
    & ./verify.ps1 -Zip $zip
    Write-Output "$zip $hash"
} finally {
    $env:LK_TEST_BINARY=$prior
    Pop-Location
}
