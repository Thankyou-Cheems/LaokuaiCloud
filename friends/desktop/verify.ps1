[CmdletBinding()]
param([Parameter(Mandatory)][string]$Zip,[string]$EasyTier)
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
Invoke-PackageCheck 'LaokuaiWindows' @('--audio-check') 'audio-check.txt'
if($EasyTier){
    $archive=(Resolve-Path -LiteralPath $EasyTier).Path
    Invoke-PackageCheck 'LaokuaiWindows' @('--prepare',('"' + $archive + '"')) 'easytier-core.exe'
}
