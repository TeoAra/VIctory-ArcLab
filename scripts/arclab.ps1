param(
    [ValidateSet('Minimo', 'Veloce', 'Riferimento', 'Qualita', 'Fluido')][string]$Profilo = 'Minimo',
    [Parameter(Mandatory)][string]$Game,
    [string]$BaseDati = (Join-Path $env:LOCALAPPDATA 'VIctory-ArcLab'),
    [switch]$PreparaShader,
    [switch]$SoloPrepara,
    [switch]$ScaldaPipelinePrima,
    [switch]$AtteseStandard,
    [switch]$DiagnosticaGpu,
    # Intervallo minimo tra i frame in ms (0 = nessun limite). -1 lascia il valore del profilo.
    [ValidateRange(0, 1000)][double]$IntervalloMs = -1,
    # Altre variabili VICTORY_* applicate per ultime, per provarle una alla volta: -Altro @{VICTORY_THIN='0'}
    [hashtable]$Altro = @{}
)

$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\target\diag\victory.exe')).ProviderPath
$gameExe = (Resolve-Path -LiteralPath $Game).ProviderPath
$base = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($BaseDati)
$gameDir = Split-Path -LiteralPath $gameExe
$logs = Join-Path $base ('log\{0}-{1}-{2}' -f (Get-Date -Format 'yyyyMMdd-HHmmss-fff'), $Profilo, $PID)

function Invoke-Belobug([string]$Nome, [string[]]$Argomenti, [bool]$Mostra) {
    $log = Join-Path $logs ($Nome + '.log')
    Write-Host "$Nome | $log"
    $ErrorActionPreference = 'Continue'
    if ($Mostra) {
        & $exe @Argomenti 2>&1 | ForEach-Object { $_.ToString() } | Tee-Object -FilePath $log | Out-Host
    } else {
        & $exe @Argomenti 2>&1 | ForEach-Object { $_.ToString() } | Set-Content -LiteralPath $log -Encoding utf8
    }
    return $LASTEXITCODE
}

$lock = [Threading.Mutex]::new($false, 'Local\VIctory-ArcLab')
$locked = $false
$inPackage = $false
$saved = @(Get-ChildItem Env:VICTORY_*)
try {
    try { $locked = $lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $locked = $true }
    if (-not $locked -or (Get-Process -Name victory -ErrorAction SilentlyContinue)) {
        throw 'Una sessione VIctory e gia in corso.'
    }

    foreach ($item in $saved) { Remove-Item -LiteralPath ('Env:' + $item.Name) }
    . (Join-Path $PSScriptRoot 'arclab-profiles.ps1')
    $minimo = $Profilo -in 'Minimo', 'Veloce'
    $console = if ($minimo) { 'series-s' } else { 'series-x' }
    $atteseBrevi = $minimo -and -not $AtteseStandard
    Set-BelobugB580Profile -Profilo $Profilo -Console $console -MemoriaCondivisa:$minimo `
        -RiduciAttese:$atteseBrevi -DiagnosticaGpu:$DiagnosticaGpu
    # Il launcher azzera tutte le VICTORY_*: l'intervallo va impostato qui, dopo il profilo.
    if ($IntervalloMs -ge 0) {
        $env:VICTORY_FRAME_INTERVAL_MS = $IntervalloMs.ToString([Globalization.CultureInfo]::InvariantCulture)
    }
    foreach ($k in $Altro.Keys) {
        if ($k -notlike 'VICTORY_*') { throw "-Altro accetta solo variabili VICTORY_*: $k" }
        if ($null -eq $Altro[$k]) { Remove-Item -LiteralPath "Env:$k" -ErrorAction SilentlyContinue }
        else { Set-Item -LiteralPath "Env:$k" -Value ([string]$Altro[$k]) }
    }
    $env:VICTORY_GAME_DIR = $gameDir
    $env:VICTORY_CACHE_DIR = Join-Path $base 'cache'
    $env:VICTORY_DATA_DIR = Join-Path $base 'data'
    [void][IO.Directory]::CreateDirectory($logs)
    Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
    $inPackage = $true

    if ($PreparaShader -or $SoloPrepara) {
        $fonti = @($gameExe)
        $archivio = Join-Path $gameDir 'shaders.rpf'
        if (Test-Path -LiteralPath $archivio -PathType Leaf) { $fonti += $archivio }
        $code = Invoke-Belobug 'shader' (@('shaders', '--jobs', '8') + $fonti) $true
        if ($code -ne 0) { exit $code }
    }

    if ($ScaldaPipelinePrima) {
        $book = Join-Path $env:VICTORY_CACHE_DIR 'pipelines\known-pipelines.bin'
        $used = Join-Path $env:VICTORY_CACHE_DIR 'pipelines\early-pipelines.txt'
        if ((Test-Path -LiteralPath $book -PathType Leaf) -and (Test-Path -LiteralPath $used -PathType Leaf)) {
            $code = Invoke-Belobug 'pipeline' @('warm', '--used', '--jobs', '4') $true
            if ($code -ne 0) {
                if ($SoloPrepara) { exit $code }
                Write-Warning "Precompilazione terminata con codice $code."
            }
        } else {
            Write-Host 'La prima partita registra le pipeline usate per la precompilazione successiva.'
        }
    }

    if ($SoloPrepara) { exit 0 }

    Write-Host "VIctory ArcLab | $Profilo | $console | $env:VICTORY_OUTPUT"
    $code = Invoke-Belobug 'avvio' @('run', $gameExe, '--execute', '--console', $console) $false
    Write-Host "Codice di uscita $code | $logs"
    exit $code
} finally {
    if ($inPackage) { Pop-Location }
    if ($locked) {
        foreach ($item in @(Get-ChildItem Env:VICTORY_*)) { Remove-Item -LiteralPath ('Env:' + $item.Name) }
        foreach ($item in $saved) { Set-Item -LiteralPath ('Env:' + $item.Name) -Value $item.Value }
        $lock.ReleaseMutex()
    }
    $lock.Dispose()
}
