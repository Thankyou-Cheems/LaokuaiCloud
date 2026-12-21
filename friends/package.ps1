[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$local=Join-Path (Split-Path $PSScriptRoot) '.local'
$dest=Join-Path $local 'Laokuai-Friends-07-win-x64.zip'
$files=@("$local/friends/Laokuai.exe","$local/friends/NAudio.dll","$local/friends/LaokuaiDSP.dll","$local/friends/SpeexDSP.txt","$local/friends/Concentus.dll","$PSScriptRoot/使用说明.txt","$PSScriptRoot/licenses/NAudio.txt","$PSScriptRoot/licenses/concentus.txt")
Compress-Archive -LiteralPath $files -DestinationPath $dest -Force
$stage=Join-Path $local ("verify-"+[Guid]::NewGuid().ToString('N'))
Expand-Archive -LiteralPath $dest -DestinationPath $stage
$contents=Get-ChildItem $stage -Recurse -File
if ($contents.Count -ne $files.Count){throw 'Unexpected package contents'}
foreach($file in $files){
    if ((Get-FileHash $file).Hash -ne (Get-FileHash (Join-Path $stage (Split-Path -Leaf $file))).Hash){throw "Mismatch $file"}
}
function Invoke-LocalCheck([string[]]$Arguments,[int]$Expected=0){
    $process=Start-Process -FilePath "$stage/Laokuai.exe" -ArgumentList $Arguments -WorkingDirectory $stage -WindowStyle Hidden -PassThru -Wait
    if($process.ExitCode -ne $Expected){throw "Failed: $Arguments exit $($process.ExitCode)"}
}
Invoke-LocalCheck @('--prepare','NAudio.txt') 1
Invoke-LocalCheck @('--prepare','../dist271/easytier-windows-x86_64-v2.7.1.zip')
Invoke-LocalCheck @('--test')
Invoke-LocalCheck @('--test-tray')
Invoke-LocalCheck @('--preview')
Get-Content "$stage/test.txt"
$hash=(Get-FileHash -LiteralPath $dest).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$dest.sha256","$hash  $(Split-Path -Leaf $dest)`n",[Text.UTF8Encoding]::new($false))
Get-FileHash $dest | Format-List Hash,Path
