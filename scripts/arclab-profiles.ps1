function Set-BelobugB580Profile {
    param(
        [Parameter(Mandatory)][ValidateSet('Minimo', 'Riferimento')][string]$Profilo,
        [ValidateSet('series-x', 'series-s')][string]$Console = 'series-x',
        [switch]$MemoriaCondivisa,
        [switch]$RiduciAttese,
        [switch]$DiagnosticaGpu
    )

    $environment = @{
        VICTORY_D3D12_ADAPTER = 'Arc(TM) B580'
        VICTORY_WARP = '0'
        VICTORY_BVH_BUILDER = '0'
        VICTORY_WAVE_WIDE = '0'
        VICTORY_RAW_VIEWS = '0'
        VICTORY_RELAY = '0'
        VICTORY_CARD_STEPS = '0'
        VICTORY_THIN = '0'
        VICTORY_UPLOAD_AHEAD = '0'
        VICTORY_INDIRECT_REST = '0'
        VICTORY_INDIRECT_BATCH = '1'
        VICTORY_SHOW_AFTER = '1'
        VICTORY_AMBIENT = '0.8'
        VICTORY_AMBIENT_AIR = '1.5'
        VICTORY_SHADER_KEY = 'source'
        VICTORY_PIPELINE_BOOK = '1'
        VICTORY_LOG = 'info'
        VICTORY_OUTPUT = '1920x1080'
        VICTORY_RENDER_SCALE = $null
        VICTORY_UPSCALER = $null
        VICTORY_PORT_CONSTANTS = '0'
        VICTORY_PORT_GUARD = '0'
        VICTORY_PORT_DESCRIPTORS = '0'
        VICTORY_PORT_JOURNAL = '0'
        VICTORY_TEXTURE_STAGE_MS = $null
        VICTORY_TEXTURE_STAGE_MB = $null
        VICTORY_TEXTURE_NO_WAIT = '0'
        VICTORY_PIPELINE_WAIT_MS = $null
        VICTORY_D3D12_DRED = 'light'
    }

    if ($Profilo -eq 'Minimo') {
        $environment.VICTORY_OUTPUT = '1280x720'
        $environment.VICTORY_RENDER_SCALE = '0.5'
        $environment.VICTORY_PORT_DESCRIPTORS = '1'
        $environment.VICTORY_PORT_JOURNAL = '1'
        $environment.VICTORY_TEXTURE_STAGE_MS = '90'
        $environment.VICTORY_TEXTURE_STAGE_MB = '96'
    }
    if ($Console -eq 'series-s') { $environment.VICTORY_UPSCALER = '6' }
    if ($MemoriaCondivisa) {
        $environment.VICTORY_PORT_CONSTANTS = '1'
        $environment.VICTORY_PORT_GUARD = '1'
    }
    if ($RiduciAttese) {
        $environment.VICTORY_TEXTURE_NO_WAIT = '1'
        $environment.VICTORY_PIPELINE_WAIT_MS = '60'
    }
    if ($DiagnosticaGpu) { $environment.VICTORY_D3D12_DRED = '1' }

    foreach ($option in $environment.GetEnumerator()) {
        $path = 'Env:' + $option.Key
        if ($null -eq $option.Value) { Remove-Item -LiteralPath $path -ErrorAction SilentlyContinue }
        else { Set-Item -LiteralPath $path -Value $option.Value }
    }
}
