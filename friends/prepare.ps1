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
Get-VerifiedArchive 'https://api.nuget.org/v3-flatcontainer/concentus/1.1.7/concentus.1.1.7.nupkg' "$local/packages/concentus.zip" '80022C6C0346FC6DFC906FD34110396EB940A5AA5D0B7FB1AE14AECC0921BF78' "$local/packages/concentus"
Get-VerifiedArchive 'https://api.nuget.org/v3-flatcontainer/naudio/1.10.0/naudio.1.10.0.nupkg' "$local/packages/naudio.zip" 'E4A80EED41DAD794695F9C114432DE4667D20BDFA80825AA94D159708CF29217' "$local/packages/naudio"
$file='easytier-windows-x86_64-v2.7.1.zip'
Get-VerifiedArchive "https://github.com/EasyTier/EasyTier/releases/download/v2.7.1/$file" "$local/dist271/$file" '6279CE18906F345345780B2F0C507125FCAE861A54C45CC62EFE58D5312DE46B' "$local/dist271"
