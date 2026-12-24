#requires -Version 7.4
[CmdletBinding(DefaultParameterSetName='Rehearse')]
param(
    [Parameter(ParameterSetName='Publish',Mandatory)][switch]$Publish,
    [Parameter(ParameterSetName='Rehearse')][switch]$Rehearse,
    [Parameter(ParameterSetName='Check',Mandatory)][switch]$Check
)
$ErrorActionPreference='Stop'
$local=Join-Path (Split-Path $PSScriptRoot) '.local'
$tools=Get-Content -Raw -LiteralPath "$local/publisher-tools.json" | ConvertFrom-Json
$mode=if($Publish){'publish'}elseif($Check){'check'}else{'rehearse'}
$vars=@{
    CARGO_HOME="$local/cargo"
    RUSTUP_HOME="$local/rustup"
    CARGO_TARGET_DIR="$local/publisher/target"
    PATH="$local/cargo/bin;$local/tools9/cmake/data/bin;$($tools.node);$env:PATH"
    PYTHONPATH="$local/update-build"
    PYTHONUTF8='1'
    GH_PROMPT_DISABLED='1'
    GIT_TERMINAL_PROMPT='0'
    WRANGLER_SEND_METRICS='false'
    WRANGLER_HIDE_BANNER='true'
    WRANGLER_LOG_SANITIZE='true'
    LK_TEST_CDN=$null
    LK_TEST_BINARY=$null
    LK_TEST_DIST=$null
}
$start=[Diagnostics.ProcessStartInfo]::new($tools.python)
$start.UseShellExecute=$false
foreach($item in '-B','-u',"$PSScriptRoot/updates/publish.py",$mode){$start.ArgumentList.Add($item)}
foreach($key in $vars.Keys){
    if($null -eq $vars[$key]){$null=$start.Environment.Remove($key)}
    else{$start.Environment[$key]=$vars[$key]}
}
$process=[Diagnostics.Process]::Start($start)
try {
    $process.WaitForExit()
    if($process.ExitCode -ne 0){throw "Publisher stopped ($($process.ExitCode))"}
} finally {$process.Dispose()}
