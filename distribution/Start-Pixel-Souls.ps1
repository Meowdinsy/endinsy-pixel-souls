[CmdletBinding()]
param(
    [string]$RandomizerPath,
    [ValidatePattern('^[A-Za-z0-9_-]{1,32}$')][string]$Profile='default',
    [switch]$NoBrowser
)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $MyInvocation.MyCommand.Path
$env:EPS_LANGUAGE_FILE=Join-Path $root 'ui-language.txt'
$dsDir=Join-Path $root 'ds'
$erDir=Join-Path $root 'er'
$dsExe=Join-Path $dsDir 'endinsy-pixel-souls.exe'
$erExe=Join-Path $erDir 'endinsy-elden-ring-live.exe'
$logs=Join-Path $root 'launcher-logs'
function Get-LocalJson([string]$Url) {
    $request=[System.Net.HttpWebRequest]::Create($Url)
    $request.Proxy=$null; $request.AllowAutoRedirect=$false; $request.Timeout=1500; $request.ReadWriteTimeout=1500
    $response=$request.GetResponse()
    try {
        $reader=[IO.StreamReader]::new($response.GetResponseStream())
        try { $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
    } finally { $response.Dispose() }
}
function Test-Port([int]$Port) {
    $client=New-Object Net.Sockets.TcpClient
    try { $async=$client.BeginConnect('127.0.0.1',$Port,$null,$null); if(-not $async.AsyncWaitHandle.WaitOne(500)){return $false};$client.EndConnect($async);return $true }
    catch { return $false } finally { $client.Dispose() }
}
function Find-ExactProcess([string]$Exe) {
    $full=[IO.Path]::GetFullPath($Exe)
    @(Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($Exe)) -ErrorAction SilentlyContinue | Where-Object { $_.Path -and [IO.Path]::GetFullPath($_.Path) -ieq $full })
}
function Parse-NetstatOwners([int]$Port,[string[]]$Lines) {
    # Match numeric endpoints/PID, never the localized LISTENING label.
    $pattern='^\s*TCP\s+127\.0\.0\.1:'+ [regex]::Escape([string]$Port) +'\s+0\.0\.0\.0:0\s+\S+\s+([0-9]+)\s*$'
    @($Lines | ForEach-Object { if($_ -match $pattern){ [int]$Matches[1] } } | Select-Object -Unique)
}
function Get-NetstatLines {
    $path=Join-Path $env:SystemRoot 'System32\netstat.exe'
    $lines=& $path -ano -p tcp
    if($LASTEXITCODE -ne 0){throw 'Could not inspect local TCP listeners.'}
    $lines
}
function Get-ListenerOwners([int]$Port) {
    try {
        @(Get-NetTCPConnection -State Listen -LocalAddress '127.0.0.1' -LocalPort $Port -ErrorAction Stop | Select-Object -ExpandProperty OwningProcess -Unique)
    }catch{
        Parse-NetstatOwners $Port @(Get-NetstatLines)
    }
}
function Assert-Ready([int]$Port,[string]$Url,[string]$Exe,[string[]]$Fields) {
    $found=@(Find-ExactProcess $Exe)
    if($found.Count -ne 1){throw "Port $Port is occupied by a different installation or inaccessible process. Close that tracker first; nothing was stopped."}
    $owners=@(Get-ListenerOwners $Port)
    if($owners.Count -ne 1 -or $owners[0] -ne $found[0].Id){throw "Port $Port belongs to another or unverifiable process. Nothing was stopped."}
    $json=Get-LocalJson $Url
    foreach($field in $Fields){if($json.PSObject.Properties.Name -notcontains $field){throw "Port $Port returned unexpected data; nothing was stopped."}}
    if($Port -eq 17848 -and ($json.demo -isnot [bool] -or $json.demo -ne $false -or $json.source -notin @('vanilla','random'))){throw 'The ER port returned a demo or an unknown mode, not a live tracker. Close that tracker first; nothing was stopped.'}
    if($Port -eq 17847 -and $json.game -ne 'ds1'){throw 'The DS port returned unexpected game data; nothing was stopped.'}
}
function Quote-Argument([string]$Value) {
    if($Value.Contains('"')){throw 'Invalid quote in path'}
    # Windows CommandLineToArgvW: double trailing backslashes before the closing quote.
    $Value=[regex]::Replace($Value,'\\+$',{param($m) $m.Value+$m.Value})
    '"' + $Value + '"'
}
function Assert-Startable([string]$Exe,[int]$Port,[string]$Url,[string[]]$Fields,[string]$Label) {
    if(Test-Port $Port){Assert-Ready $Port $Url $Exe $Fields;return}
    if(@(Find-ExactProcess $Exe).Count -gt 1){throw "$Label has multiple instances; nothing was stopped."}
}
function Start-Engine([string]$Exe,[string]$Dir,[string]$Arguments,[int]$Port,[string]$Url,[string[]]$Fields,[string]$Label) {
    if(Test-Port $Port){Assert-Ready $Port $Url $Exe $Fields;Write-Host "$Label already running.";return}
    $found=@(Find-ExactProcess $Exe)
    if($found.Count -gt 1){throw "$Label has multiple instances; nothing was stopped."}
    if($found.Count -eq 1){$process=$found[0]}else{
        $stamp=Get-Date -Format 'yyyyMMdd-HHmmss-fff'
        $out=Join-Path $logs "$Label-$stamp.stdout.txt"
        $err=Join-Path $logs "$Label-$stamp.stderr.txt"
        $process=Start-Process -FilePath $Exe -WorkingDirectory $Dir -ArgumentList $Arguments -WindowStyle Hidden -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
    }
    for($i=0;$i -lt 80;$i++){
        Start-Sleep -Milliseconds 250
        if(Test-Port $Port){Assert-Ready $Port $Url $Exe $Fields;Write-Host "$Label ready.";return}
        $process.Refresh()
        if($process.HasExited){throw "$Label exited. See launcher-logs for diagnostics; no other processes were stopped."}
    }
    throw "$Label did not become ready in 20 seconds. See launcher-logs; no processes were stopped."
}
try {
    foreach($p in @($dsExe,$erExe,(Join-Path $erDir 'research\er-vanilla-map.tsv'),(Join-Path $erDir 'research\er-arena-meta.tsv'))){
        if(-not(Test-Path -LiteralPath $p -PathType Leaf)){throw "Missing package file: $p"}
    }
    if([string]::IsNullOrWhiteSpace($RandomizerPath)){
        $RandomizerPath=Join-Path $root 'randomizer-not-configured'
    }else{
        $RandomizerPath=[IO.Path]::GetFullPath($RandomizerPath)
        if(-not(Test-Path -LiteralPath $RandomizerPath -PathType Container)){throw 'Invalid randomizer folder. Supply the directory containing event and spoiler_logs.'}
    }
    $dsFields=@('cards','seed','game')
    $erFields=@('run','seed','wins','mainWins','allWins','demo','source')
    $erArgs='unified '+(Quote-Argument $RandomizerPath)+' '+(Quote-Argument $Profile)
    # Fail before either new process launches when a conflict is already observable.
    Assert-Startable $dsExe 17847 'http://127.0.0.1:17847/state/ds1' $dsFields 'DS'
    Assert-Startable $erExe 17848 'http://127.0.0.1:17848/state' $erFields 'ER'
    New-Item -ItemType Directory -Force -Path $logs | Out-Null
    Start-Engine $dsExe $dsDir 'ui' 17847 'http://127.0.0.1:17847/state/ds1' $dsFields 'DS'
    try{
        Start-Engine $erExe $erDir $erArgs 17848 'http://127.0.0.1:17848/state' $erFields 'ER'
    }catch{throw "DS was ready, but ER could not become ready. DS may remain running. Close it manually if desired; no processes were stopped. $($_.Exception.Message)"}
    if(-not $NoBrowser){Start-Process 'http://127.0.0.1:17847/'}
}catch{Write-Host ("Pixel Souls: "+$_.Exception.Message) -ForegroundColor Red;exit 1}
