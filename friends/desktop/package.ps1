[CmdletBinding()]
param([switch]$UsePinnedNetwork)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$local=Join-Path (Split-Path (Split-Path $PSScriptRoot)) '.local'
$version=(Get-Content -LiteralPath "$PSScriptRoot/package.json" -Raw | ConvertFrom-Json).version
if($version -notmatch '^0\.1\.0-beta\.(\d+)$'){throw 'Unexpected package version'}
$number=([int]$Matches[1]).ToString('D2')
$out=Join-Path $local "friends$number"
$prior=$env:LK_TEST_BINARY
Push-Location $PSScriptRoot
try {
    New-Item -ItemType Directory -Force -Path $out|Out-Null
    if($UsePinnedNetwork){
        foreach($name in 'Wintun.txt','EasyTier-dependencies.txt','GPL-3.0.txt','LGPL-3.0.txt'){
            Copy-Item -LiteralPath "$local/embedded272/$name" -Destination $out
        }
    }else{
        pwsh -NoProfile -File ../et/build.ps1 -Destination $out
    }
    & ../speex.ps1 -Destination $out
    New-Item -ItemType Directory -Force -Path icons|Out-Null
    & ../app-icon.ps1 -File "$PSScriptRoot/icons/icon.ico"
    npm.cmd ci --prefer-offline --ignore-scripts --no-audit --no-fund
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
    $zip=Join-Path $local "Laokuai-Friends-$number-win-x64.zip"
    Compress-Archive -LiteralPath ($names|ForEach-Object {Join-Path $out $_}) -DestinationPath $zip -Force
    $hash=(Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content "$zip.sha256" "$hash  $(Split-Path $zip -Leaf)" -Encoding ascii
    & ./verify.ps1 -Zip $zip
    Write-Output "$zip $hash"
} finally {
    $env:LK_TEST_BINARY=$prior
    Pop-Location
}
