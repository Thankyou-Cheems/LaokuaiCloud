[CmdletBinding()]
param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference='Stop'
$work=Join-Path (Split-Path $PSScriptRoot) '.local/packages'
$archive=Join-Path $work 'speexdsp-1.2.1.tar.gz'
if(!(Test-Path -LiteralPath $archive)){
    Invoke-WebRequest 'https://downloads.xiph.org/releases/speex/speexdsp-1.2.1.tar.gz' -OutFile $archive
}
if((Get-FileHash $archive).Hash -ne '8C777343E4A6399569C72ABC38A95B24DB56882C83DBDB6C6424A5F4AEB54D3D'){throw 'SpeexDSP checksum mismatch'}
tar -xf $archive -C $work
if($LASTEXITCODE){throw 'SpeexDSP extraction failed'}
$src=Join-Path $work 'speexdsp-1.2.1'
$units='mdf','preprocess','fftwrap','smallft','filterbank' | ForEach-Object {"$src/libspeexdsp/$_.c"}
Push-Location $src
try{
    $notice=Get-Content COPYING -Raw
    foreach($file in $units){
        $header=[regex]::Match((Get-Content $file -Raw),'(?s)/\*.*?\*/').Value
        $notice+="`r`n$(Split-Path $file -Leaf)`r`n$header`r`n"
    }
    [IO.File]::WriteAllText("$Destination/SpeexDSP.txt",$notice,[Text.UTF8Encoding]::new($false))
}finally{Pop-Location}
