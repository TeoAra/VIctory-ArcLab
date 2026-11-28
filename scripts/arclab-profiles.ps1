function Set-BelobugB580Profile {
    param(
        [Parameter(Mandatory)][ValidateSet('Minimo', 'Veloce', 'Riferimento', 'Qualita', 'Fluido')][string]$Profilo,
        [ValidateSet('series-x', 'series-s')][string]$Console = 'series-x',
        [switch]$MemoriaCondivisa,
        [switch]$RiduciAttese,
        [switch]$DiagnosticaGpu
    )

    if ($Profilo -in 'Qualita', 'Fluido') {
        # The layer's own defaults at 1080p on the Series X profile: only the card, the output
        # size, the cache keys the other profiles share, diagnostics, and the alias textures
        # as floats (without it the B580 stops in the R9G9B9E5 copies).
        $environment = @{
            VICTORY_D3D12_ADAPTER = 'Arc(TM) B580'
            VICTORY_OUTPUT = '1920x1080'
            VICTORY_ALIAS_FLOAT = '1'
            VICTORY_SHADER_KEY = 'source'
            VICTORY_PIPELINE_BOOK = '1'
            VICTORY_LOG = 'info'
            VICTORY_D3D12_DRED = if ($DiagnosticaGpu) { '1' } else { 'light' }
            # Belobug's play.ps1 (without -Safe), as the AMD results are run, but for its relay
            # and card steps (VICTORY_RELAY, VICTORY_RELAY_COPY, VICTORY_CARD_STEPS), which
            # stopped the B580's card. With the layer's defaults alone, one 1080p run spent
            # 3.2 s a frame waiting to refresh textures, the card 8 % busy.
            VICTORY_TEXTURE_NO_WAIT = '1'
            # The relay is on by default (1). Two 1080p runs with it ended in an access violation
            # inside Intel's driver while a compute dispatch's root views were set (95 and 466 s);
            # the profiles with it off never did.
            VICTORY_RELAY = '0'
            # Console wave64 programs whose shared memory is read and written in a lane branch
            # are refused by a host of 32-lane waves (WaveSize(64)). VICTORY_WAVE_WIDE=1 takes the
            # branches around it by the whole console wave and makes 3 of the 5 the B580 refused
            # (groups of 64 threads), but both B580 runs with it stopped the card about 55 s in,
            # in compute cabb87599722e59a (whose own translation it leaves alike), as runs
            # 121-124 lost the card on AMD: =1 changes 55 programs, ptfx_CS_lightAtlas_Sprite
            # (run just before the stop) and _Trail among them. =last takes that form only for the
            # 21 programs every other form leaves on 64-lane waves (refused here otherwise).
            VICTORY_WAVE_WIDE = 'last'
            # 16-bit depth textures (the shadow maps) made 32-bit float: shadow-map draws into D16
            # arrays ended runs in page faults no allocation holds; with this, one 233 s run
            # (closed by hand) under the debug layer, which found nothing wrong with the change.
            VICTORY_DEPTH16_AS_32 = '1'
            VICTORY_WIDE_BACK = '1'
            VICTORY_CARD_REHASH_RUNS = '1'
            VICTORY_JOIN_COPIES = '1'
            VICTORY_INDIRECT_WINDOW = '1'
            VICTORY_INDIRECT_BATCH = '2'
            VICTORY_MAP_THREADS = '1'
            VICTORY_TITLE_PRIORITIES = '0'
            VICTORY_CARD_AWAKE = '1'
            VICTORY_SHOW_AFTER = '1'
            VICTORY_AMBIENT = '0.8'
            VICTORY_THIN = '1'
            VICTORY_JOIN_PARTS = '8'
            VICTORY_UPLOAD_AHEAD = '1'
        }
        if ($Profilo -eq 'Fluido') {
            $environment.VICTORY_OUTPUT = '1280x720'
            $environment.VICTORY_FRAME_INTERVAL_MS = '0'
            $environment.VICTORY_WAVE_PAIRS = '1'
            $environment.VICTORY_WIDE_MERGE = '1'
            $environment.VICTORY_HELPER_PRIORITY = '1'
            # Shadow-map draw associated with device removal on Arc, followed by
            # the profiled strand simulation and its draw shaders from v1.0.2.1.
            # Keep the shared software clear that runs with the strand passes.
            $environment.VICTORY_SKIP_PIPELINES = @(
                '7972997d15fd9e69',
                '006d583a371f22ec', '010a50ce68d02c16', '098fc28e44347a00', '0e45e59e93b736e4',
                '1547305c505a7559', '1ea7e2dbf731c8dc', '21d27f785da6d2b1', '251d57fa0adf0b53',
                '25c5ee5063e1a41f', '269b802f878c24e1', '2a3522dae6b66c17', '4115dd63f99a09d7',
                '444715459ad11d5c', '44bb2d65d51ba5d1', '4a05640ec16718ad', '4e425adf8edeb96f',
                '5b6eed17c131f881', '5da83868971acee9', '76ebccca0fd3851e', '8080af82aaac33df',
                '889d32cc4e668148',
                '43cfb5b69105e332', 'e38865315b050ed9', '1df91ec81a678fd0', '643101624bd14159',
                'ae6c164eea5aa84b', 'f9f378aa4d487320', '0ce887704e52e51d', '4454eab1bf64eca9',
                '2d0cace65bc05bb2', '62306a1922b106e8', 'f758c2f8e6b9b517', '316642a29f9cd8b4'
            ) -join ','
        }
        foreach ($option in $environment.GetEnumerator()) { Set-Item -LiteralPath ('Env:' + $option.Key) -Value $option.Value }
        return
    }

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

    if ($Profilo -in 'Minimo', 'Veloce') {
        $environment.VICTORY_OUTPUT = '1280x720'
        $environment.VICTORY_RENDER_SCALE = '0.5'
        $environment.VICTORY_PORT_DESCRIPTORS = '1'
        $environment.VICTORY_PORT_JOURNAL = '1'
        $environment.VICTORY_TEXTURE_STAGE_MS = '90'
        $environment.VICTORY_TEXTURE_STAGE_MB = '96'
    }
    if ($Profilo -eq 'Veloce') {
        # Minimo plus the CPU-side settings of Belobug's scripts\play.ps1 (without -Safe), which
        # the AMD results come from. Its relay (VICTORY_RELAY=2, VICTORY_RELAY_COPY=1) and card
        # steps (VICTORY_CARD_STEPS=2) stay off: on the B580 (driver 32.0.101.9175, TdrDelay 10)
        # they hung a dispatch for 11.5 s before the world loaded; without them the world was
        # reached at 3.9 fps, 255 ms/frame, then a CopyTextureRegion hung for 11.3 s. One run each.
        # That copy is the alias copy of an R32_UINT texture read as R9G9B9E5_SHAREDEXP
        # (VICTORY_ALIAS_COPY=0 skips it: wrong lighting). With it and renderer port 2 off, one
        # 558 s run (about 440 s in the world, 3.1 fps on average, 337 ms/frame, 173 on the GPU)
        # ended without a device removal; with port 2 off alone, a page fault in a shadow-map
        # mesh draw still ended a run, so its part is not settled.
        # VICTORY_ALIAS_COMPUTE=1 (the first half by a shader) was tried instead: two runs, both
        # ended about 52 s in, before the world, with the card stopped 11-13 s in a copy right
        # after that shader (the second half, buffer to R9G9B9E5). VICTORY_ALIAS_FLOAT=1: no copy;
        # the R9G9B9E5 views show R16G16B16A16_FLOAT textures a shader decodes into. Unmeasured.
        $environment.VICTORY_ALIAS_FLOAT = '1'
        $environment.VICTORY_PORT_DESCRIPTORS = '0'
        $environment.VICTORY_CARD_AWAKE = '1'
        $environment.VICTORY_CARD_REHASH_RUNS = '1'
        $environment.VICTORY_THIN = '1'
        $environment.VICTORY_JOIN_PARTS = '8'
        $environment.VICTORY_JOIN_COPIES = '1'
        $environment.VICTORY_UPLOAD_AHEAD = '1'
        $environment.VICTORY_INDIRECT_BATCH = '2'
        $environment.VICTORY_INDIRECT_WINDOW = '1'
        $environment.VICTORY_WIDE_BACK = '1'
        $environment.VICTORY_MAP_THREADS = '1'
        $environment.VICTORY_TITLE_PRIORITIES = '0'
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
