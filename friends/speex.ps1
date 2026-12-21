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
$vc=(Get-ChildItem 'C:/Program Files/Microsoft Visual Studio/2022/Community/VC/Tools/MSVC' -Directory | Sort-Object Name -Descending | Select-Object -First 1).FullName
$kit="C:/Program Files (x86)/Windows Kits/10"
$ver=(Get-ChildItem "$kit/Include" -Directory |Sort-Object Name -Descending |Select-Object -First 1).Name
$bin="$vc/bin/Hostx64/x64"
$includes=@("$vc/include","$kit/Include/$ver/ucrt","$kit/Include/$ver/shared","$kit/Include/$ver/um","$src/win32","$src/include","$src/libspeexdsp") | ForEach-Object {"/I$_"}
$exports='echo_state_init','echo_state_destroy','echo_ctl','echo_playback','echo_capture','preprocess_state_init','preprocess_state_destroy','preprocess_ctl','preprocess_run' | ForEach-Object {"/EXPORT:speex_$_"}
$units='mdf','preprocess','fftwrap','smallft','filterbank' | ForEach-Object {"$src/libspeexdsp/$_.c"}
Push-Location $src
try{
    & "$bin/cl.exe" /nologo /LD /MT /O2 /DHAVE_CONFIG_H /D_CRT_SECURE_NO_WARNINGS @includes @units /link /Brepro "/OUT:$Destination/LaokuaiDSP.dll" "/IMPLIB:$src/LaokuaiDSP.lib" "/LIBPATH:$vc/lib/x64" "/LIBPATH:$kit/Lib/$ver/ucrt/x64" "/LIBPATH:$kit/Lib/$ver/um/x64" @exports
    if($LASTEXITCODE){throw 'SpeexDSP compilation failed'}
    $notice=Get-Content COPYING -Raw
    foreach($file in $units){
        $header=[regex]::Match((Get-Content $file -Raw),'(?s)/\*.*?\*/').Value
        $notice+="`r`n$(Split-Path $file -Leaf)`r`n$header`r`n"
    }
    [IO.File]::WriteAllText("$Destination/SpeexDSP.txt",$notice,[Text.UTF8Encoding]::new($false))
}finally{Pop-Location}
