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
$file='easytier-windows-x86_64-v2.7.2.zip'
Get-VerifiedArchive "https://github.com/EasyTier/EasyTier/releases/download/v2.7.2/$file" "$local/dist272/$file" 'DB80FA6721DF18CD2A11DF9A9EE5061FC39D6CE2FFCA005F213EB2B5D9C8BC95' "$local/dist272"
