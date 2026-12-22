[CmdletBinding()]
param([switch]$Reuse)
$ErrorActionPreference='Stop'
$friends=Split-Path (Split-Path $PSScriptRoot)
$local=Join-Path (Split-Path $friends) '.local'
if(!$Reuse){ & "$friends/build.ps1" }
$dest=Join-Path $local 'friends08'
New-Item -ItemType Directory -Force -Path $dest|Out-Null
foreach($file in 'Concentus.dll','NAudio.dll','LaokuaiDSP.dll','SpeexDSP.txt','NAudio.txt','concentus.txt'){
    $src=if($file -in @('NAudio.txt','concentus.txt')){"$friends/licenses/$file"}else{"$local/friends/$file"}
    Copy-Item $src "$dest/$file" -Force
}
$compiler='C:/Program Files/Microsoft Visual Studio/2022/Community/MSBuild/Current/Bin/Roslyn/csc.exe'
$fx="C:/Program Files (x86)/Reference Assemblies/Microsoft/Framework/.NETFramework/v4.8"
$refs=@('mscorlib','System','System.Core','System.IO.Compression','System.Drawing','System.Security','System.Xaml','System.Xml','WindowsBase','PresentationCore','PresentationFramework','System.Web.Extensions','System.Windows.Forms','Microsoft.CSharp','Facades/System.Runtime','Facades/System.Collections','Facades/System.IO','Facades/System.Diagnostics.Debug') | ForEach-Object {"/r:$fx/$_.dll"}
$src='AudioChecks','AudioPort','Chimes','GameNames','Group','Keys','MicChain','MicTrial','Network','Quality','Runtime','Sound' |ForEach-Object {"$friends/$_.cs"}
& $compiler /nologo /nowarn:0649 /define:WINDOWS_BRIDGE /noconfig /nostdlib /target:winexe /platform:x64 /optimize+ /langversion:latest /codepage:65001 "/out:$dest/LaokuaiWindows.exe" @refs "/r:$dest/NAudio.dll" "/r:$dest/Concentus.dll" @src "$PSScriptRoot/Bridge.cs" "$PSScriptRoot/AudioWorker.cs"
if($LASTEXITCODE){throw 'Windows adapter build failed'}
$legacy=(Get-ChildItem -LiteralPath $friends -Filter '*.cs').FullName
& $compiler /nologo /noconfig /nostdlib /target:exe /platform:x64 /optimize+ /langversion:latest /codepage:65001 /main:Laokuai.LegacyProbe "/out:$dest/LegacyProbe.exe" @refs "/r:$dest/NAudio.dll" "/r:$dest/Concentus.dll" @legacy "$PSScriptRoot/LegacyProbe.cs"
if($LASTEXITCODE){throw 'Interop fixture build failed'}
