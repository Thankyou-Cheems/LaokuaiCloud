[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$local=Join-Path (Split-Path $PSScriptRoot) '.local'
function Get-VerifiedArchive([string]$Url,[string]$Path,[string]$Sha,[string]$Target) {
    New-Item -Force -ItemType Directory -Path (Split-Path $Path) | Out-Null
    if(!(Test-Path -LiteralPath $Path)){Invoke-WebRequest -Uri $Url -OutFile $Path}
    if((Get-FileHash -LiteralPath $Path).Hash -ne $Sha){throw "SHA256 mismatch in $Path"}
    Expand-Archive -LiteralPath $Path -DestinationPath $Target -Force
}
$file='easytier-windows-x86_64-v2.7.1.zip'
Get-VerifiedArchive "https://github.com/EasyTier/EasyTier/releases/download/v2.7.1/$file" "$local/dist271/$file" '6279CE18906F345345780B2F0C507125FCAE861A54C45CC62EFE58D5312DE46B' "$local/dist271"
