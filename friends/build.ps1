[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$work=Join-Path $root '.local'
$dest=Join-Path $work 'friends'
New-Item -ItemType Directory -Force -Path $dest | Out-Null
$et=Join-Path $work 'dist271/easytier-windows-x86_64'
$lib=Join-Path $work 'packages'
$files=@{
    "$et/easytier-core.exe"='F0EBBA93149FAD5F520B9F35486F97459E5CBC949A70B9617B051E7E5260DAA9'
    "$et/easytier-cli.exe"='F37C5232D00A06A261EAB22D048128F4F3300179EC37D5C7FDE311880345A85A'
    "$et/Packet.dll"='C7C03A87EAC7243CCBE331554624B18803010B740E311FC8CFDDB573096EACAC'
    "$et/wintun.dll"='E5DA8447DC2C320EDC0FC52FA01885C103DE8C118481F683643CACC3220DAFCE'
    "$lib/concentus/lib/portable-net45%2Bwin%2Bwpa81%2Bwp80/Concentus.dll"='B536A1E869D447147333864451C51CEAB4804957857DD97914751FBA32EBE0CC'
    "$lib/naudio/lib/net35/NAudio.dll"='BC4BACC3B8B28D898F1671B79F216CCA439F95EB60CD32D3E3ECAFBECAC42780'
}
foreach($entry in $files.GetEnumerator()){
    if ((Get-FileHash -LiteralPath $entry.Key).Hash -ne $entry.Value){throw "Unexpected dependency $($entry.Key)"}
    Copy-Item -LiteralPath $entry.Key -Destination $dest -Force
}
& "$PSScriptRoot/speex.ps1" -Destination $dest
$compiler='C:/Program Files/Microsoft Visual Studio/2022/Community/MSBuild/Current/Bin/Roslyn/csc.exe'
$fx="C:/Program Files (x86)/Reference Assemblies/Microsoft/Framework/.NETFramework/v4.8"
$refs=@('mscorlib','System','System.Core','System.IO.Compression','System.Drawing','System.Security','System.Xaml','System.Xml','WindowsBase','PresentationCore','PresentationFramework','System.Web.Extensions','System.Windows.Forms','Microsoft.CSharp','Facades/System.Runtime','Facades/System.Collections','Facades/System.IO','Facades/System.Diagnostics.Debug') | ForEach-Object {"/r:$fx/$_.dll"}
$src=(Get-ChildItem -LiteralPath $PSScriptRoot -Filter '*.cs').FullName
& "$PSScriptRoot/app-icon.ps1" -File "$work/Laokuai.ico"
& $compiler /nologo "/win32icon:$work/Laokuai.ico" /noconfig /nostdlib /target:winexe /platform:x64 /optimize+ /langversion:latest /codepage:65001 "/out:$dest/Laokuai.exe" @refs "/r:$dest/NAudio.dll" "/r:$dest/Concentus.dll" "/resource:$PSScriptRoot/Main.xaml,Main.xaml" "/resource:$work/Laokuai.ico,Laokuai.ico" @src
if($LASTEXITCODE){throw 'Compilation failed'}
Write-Output $dest
