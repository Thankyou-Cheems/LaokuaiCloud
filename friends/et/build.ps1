[CmdletBinding()]
param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$local=Join-Path (Split-Path (Split-Path $PSScriptRoot)) '.local'
$target=Join-Path $local 'target-et272'
$repo=Join-Path $local 'et272'
$patch=Join-Path $PSScriptRoot 'room.patch'
$pin='2d5d1c9ee8538dbed4e3111f4f19e73a279a7d3c'
$features='aes-gcm,socks5,quic,cli,tun,magic-dns,smoltcp,management,endpoint-discovery,tcp-hole-punch'
$embedded=(New-Item -ItemType Directory -Force (Join-Path $local 'embedded272')).FullName
$dest=(New-Item -ItemType Directory -Force $Destination).FullName
if(!(Test-Path $repo)){
    git -c core.autocrlf=false clone --depth 1 --branch v2.7.2 https://github.com/EasyTier/EasyTier.git $repo
}
Push-Location $repo
try {
    if((git rev-parse HEAD) -ne $pin){throw 'Unexpected EasyTier revision'}
    if(!(git diff --name-only HEAD)){
        git apply --unidiff-zero --check $patch
        git apply --unidiff-zero $patch
    }
    git apply --unidiff-zero --reverse --check $patch
    $actual=Join-Path $local 'et272-changes.patch'
    git -c core.abbrev=7 diff -U0 --output=$actual HEAD
    if([IO.File]::ReadAllText($actual).Replace("`r","") -cne [IO.File]::ReadAllText($patch).Replace("`r","")){
        throw 'Unexpected EasyTier changes. Use a clean build directory.'
    }
    Copy-Item "$PSScriptRoot/room.rs" easytier-core/src/peers/room.rs -Force
    $env:CARGO_TARGET_DIR=$target
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL='1'
    $env:CARGO_PROFILE_RELEASE_LTO='false'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS='32'
    $env:CARGO_PROFILE_RELEASE_DEBUG='0'
    $env:CARGO_PROFILE_RELEASE_INCREMENTAL='true'
    $env:CARGO_PROFILE_RELEASE_STRIP='symbols'
    cargo build --release --locked -p easytier --bin easytier-core --bin easytier-cli --no-default-features --features $features
    Copy-Item "$target/release/easytier-core.exe" "$embedded/laokuai-core.exe" -Force
    Copy-Item "$target/release/easytier-cli.exe" "$embedded/laokuai-cli.exe" -Force
    $driver='easytier/third_party/x86_64/wintun.dll'
    if((Get-FileHash $driver).Hash -ne 'E5DA8447DC2C320EDC0FC52FA01885C103DE8C118481F683643CACC3220DAFCE'){throw 'Unexpected Wintun'}
    Copy-Item $driver $embedded -Force
    Copy-Item "$PSScriptRoot/Wintun.txt" $dest -Force
    Copy-Item LICENSE "$dest/LGPL-3.0.txt" -Force
    Copy-Item "$PSScriptRoot/GPL-3.0.txt" $dest -Force
    cargo tree --edges normal,build --target x86_64-pc-windows-msvc --locked -p easytier --no-default-features --features $features --prefix none --format '{p} {l}' | ForEach-Object {
        $_.Replace($repo,'EasyTier').Replace(' (*)','')
    } | Sort-Object -Unique | Set-Content "$dest/EasyTier-dependencies.txt" -Encoding utf8
    foreach($name in 'Wintun.txt','GPL-3.0.txt','LGPL-3.0.txt','EasyTier-dependencies.txt'){
        Copy-Item -LiteralPath "$dest/$name" -Destination $embedded -Force
    }
} finally { Pop-Location }
