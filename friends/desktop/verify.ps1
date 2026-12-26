[CmdletBinding()]
param([Parameter(Mandatory)][string]$Zip)
$ErrorActionPreference='Stop'
$path=(Resolve-Path -LiteralPath $Zip).Path
$expected=((Get-Content -LiteralPath "$path.sha256" -Raw).Trim() -split '\s+')[0]
if((Get-FileHash $path).Hash -ne $expected){throw 'ZIP hash mismatch'}
$dir=Join-Path (Split-Path $path) ("smoke-"+[guid]::NewGuid().ToString("N"))
Expand-Archive -LiteralPath $path -DestinationPath $dir
function Invoke-PackageCheck([string]$Name,[string[]]$Arguments,[string]$Marker){
    $process=Start-Process -FilePath "$dir/$Name.exe" -WorkingDirectory $dir -WindowStyle Hidden -ArgumentList $Arguments -PassThru
    if(!$process.WaitForExit(24000)){$process.Kill();throw "$Name $Marker timeout"}
    if($process.ExitCode -ne 0 -or !(Test-Path -LiteralPath "$dir/$Marker")){throw "$Name $Marker check failed ($($process.ExitCode))"}
    Write-Output "$Marker OK"
}
Invoke-PackageCheck 'Laokuai' @('--smoke') 'smoke-ok.txt'
Invoke-PackageCheck 'Laokuai' @('--audio-check') 'audio-check.txt'
$runtime=Join-Path $dir 'lk-network-272'
Set-Content "$dir/easytier-core.exe" 'unrelated'
Invoke-PackageCheck 'Laokuai' @('--prepare') 'lk-network-272/laokuai-core.exe'
Set-Content "$runtime/laokuai-core.exe" 'damaged'
Invoke-PackageCheck 'Laokuai' @('--prepare') 'lk-network-272/laokuai-cli.exe'
if((Get-Content "$dir/easytier-core.exe") -ne 'unrelated'){throw 'Unexpected change to external core'}
foreach($name in 'laokuai-core.exe','laokuai-cli.exe','wintun.dll'){
    $embedded=Join-Path (Split-Path $path) "embedded272/$name"
    if((Test-Path $embedded) -and (Get-FileHash "$runtime/$name").Hash -ne (Get-FileHash $embedded).Hash){throw "Wrong $name"}
    if((Get-Item "$runtime/$name").Length -lt 100000){throw "Invalid $name"}
}
