# Intel Arc B580: status, findings and open problems

State on 2026-11-27, branch `a-publier`. One Intel Arc B580 12 GB, Windows
driver 32.0.101.9175 (dated 2026-04-11), `TdrDelay` raised to 10 s. Every
result below is from one run unless it says otherwise; logs stay outside the
repository (see [the asset policy](asset-policy.md)).

## How to run

```powershell
cargo build --locked --profile diag -p victory --features diagnostics
.\scripts\arclab.ps1 -Game <game exe> -Profilo Qualita -IntervalloMs 0 -DiagnosticaGpu
```

`-Profilo Qualita` is the current reference: Series X, 1920x1080, full render
scale, the layer's defaults plus the CPU-side settings of Belobug's `play.ps1`
(without its relay and card steps), and the Arc switches below.
`-Altro @{VICTORY_X='1'}` adds any switch for one run; `-PreparaShader` is
needed after a change of a switch that is part of the shader cache key
(`crates/victory-gpu/src/shader_cache.rs`).

## Where it stands

- 1080p Series X: 1.7-3.3 fps, 300-600 ms a frame, the card 52-66 % busy,
  130-250 ms of GPU time a frame.
- Runs of 2-8 minutes in the world end mostly by hand now; the shadow-map
  page fault below ended most runs before `VICTORY_DEPTH16_AS_32`.
- The picture: lighting on sunlit surfaces is right; interiors are dark, a
  vertical strip about a quarter of the screen wide on the left differs from
  the rest (blocks of dark squares in it), and lit surfaces have blocky dark
  specks. See "Open: the picture".

## Switches added for the B580 (all off by default, on in Qualita)

| switch | what | why |
|---|---|---|
| `VICTORY_ALIAS_FLOAT=1` | R9G9B9E5 views the title places over R32_UINT textures show R16G16B16A16_FLOAT textures a shader decodes into (`texture/through.rs`) | the card stopped 11-20 s in the copies through a buffer between the two formats (both halves, separately) |
| `VICTORY_WAVE_WIDE=last` | wave-wide branches only for programs every other form leaves on 64-lane waves (`emit/mod.rs`) | `=1` changed 55 programs, `ptfx_CS_lightAtlas_Sprite` among them, and stopped the card 55 s in (as runs 121-124 on AMD); `last` changes 21 and turned 3 of 5 refused pipelines into wave32 ones |
| `VICTORY_DEPTH16_AS_32=1` | 16-bit depth textures (shadow maps) are 32-bit float on the host, views, pipelines and twins with them (`resource.rs`) | shadow-map draws into D16 arrays ended runs in page faults (see below) |
| `VICTORY_RELAY=0` | (Belobug's relay off) | two runs with it ended in an access violation inside `igd12um64xe2.dll` |
| `VICTORY_PORT_DESCRIPTORS=0` (Veloce) | renderer port 2 off | not settled: a page fault ended a run with it off too |

Experiments kept off: `VICTORY_ALIAS_COPY=0` (skip alias copies, lighting
wrong), `VICTORY_ALIAS_COMPUTE=1` (first half of the copy by a shader, the
second half still stopped the card), `VICTORY_DEPTH_PS_DROP=1` (depth-only
mesh pipelines without their pixel shader).

## Bugs found and fixed in the layer

- Device-removed reports: the marker of a command is now found past the
  barriers between them; zero fills of textures and fresh tiles are noted;
  a 48-bit faulting address is sign-extended (the B580 reports
  `0x8000_xxxx_xxxx`) before it is looked up (`host.rs`).
- A pass of ours recorded while a draw is bound (the alias decode) set the
  list's compute root signature; the draw's root views were then set on it:
  an access violation in Intel's driver during compute `ExecuteIndirect`.
  `State::bind` now stops wherever such a pass may have been recorded and
  binds again (`draw.rs`). The debug layer (`VICTORY_D3D12_DEBUG=1`) is the way
  to check: message id 711, "declares parameter [1] with type 32bit
  constants". The last check point (after `heap_buffers`) is not verified in
  a run yet.

## Open: crashes

- **Shadow-map page fault** (before `VICTORY_DEPTH16_AS_32`): mesh draws
  `MS_VS_Depth` / `MS_VS_DepthSkin` (+ `PS_LinearDepthOpaque`, which writes
  `SV_Depth`) into D16 texture arrays (256-1024 px, three slices, also written
  as UAV through a colour twin), 56-513 s in. Not the cause, each by its own
  run: texture sweep, texture pool, renderer port 2, depth twins, the alias
  copies, the mesh shaders' 32 KiB output cap, the pixel shader (gone, still
  faults). With each mesh draw cut to one pixel (`VICTORY_MESH_TEST=scissor`)
  481 s without one. DRED gives no allocation list on this driver. With
  `VICTORY_DEPTH16_AS_32=1`: two runs of 185-233 s without one; not enough
  to call it fixed. A driver update is worth a try.
- **A dispatch stopped 11-13 s** at about 55 s with `VICTORY_WAVE_WIDE=1`
  (not with `last`).
- **Debug layer, 207-263 times a run**: a root SRV whose buffer is in
  `COPY_DEST` at `ExecuteCommandLists` ("Using SetComputeRootShaderResourceView
  ... Resource state ... COPY_DEST"). The comparison list now runs in a
  separate queue submission so the copied buffers decay to `COMMON`.

## Open: the picture

- Without ray tracing the title's indirect light is missing
  ([fork-ray-tracing.md](fork-ray-tracing.md)): interiors are black where the sun
  does not reach, and the screen-probe resolve leaves "in blocks of tiles what
  the probes' memory held". `VICTORY_AMBIENT` (0.8; 1 tried) is the stand-in.
- **Ray tracing on the B580** (`VICTORY_BVH_BUILDER=1`): the builder runs, but a
  frame in the world took about 6 s of GPU time and the card stopped 13.5 s in
  compute `b0fc38d36f25b863` (512 groups, repeated). Not usable as is.
- **The left strip, a quarter of the screen wide**, at 720p and at 1080p alike:
  a screen-space compute pass that covers or maps a quarter of the screen
  differently. Suspects: the 37 wave64 programs the B580 runs in the
  APPROXIMATE forms (each 32-lane half-wave takes its own wave results). The
  list, from translating everything with `VICTORY_WAVE_LOCAL=idiom` (which
  refuses those forms) against the current translation:
  - `shadowmask`: `CS_GenerateShadowMasks` (+ `_HairOnly`, `_Raytraced`),
    `CS_RTConstantCostShadowsTileClassificationNormalCones`,
    `CS_TraceShadowRays_Full`, `_Fullres`, `_ScreenSpaceOnlyFullRes`
  - `sr_denoising`: `CS_TemporalResolveOpaque`(`2`),
    `CS_TemporalResolve1/2_Opaque_FrameStatistics`
  - `indirect_light_probes`: `CS_IrradianceCache_IntegrateIrradianceSH`,
    `_Shade`, `_ShadeSecondary`
  - `indirect_diffuse_lighting`: `CS_DeferredFallback_BVH`, `_Fallback`, `_Voxels`
  - `tiled_lighting`: `CS_ClusterLightsWorldSpace` (+ `IntensityBased`)
  - `sr_tracing`: `CS_DeferredFallbacksAlpha_SkyProbe`, `CS_ResolveVolumetrics`
  - others: `scattering_transmittance_system` (4), `lens_flares` (4),
    `ptfx_CS_lightAtlas_Sprite`/`_Trail`, `vfx_proj_decal_vbuffer` (2),
    `firevbuffer`, `shader_binning_utils`, `GS_VoxelizeGeneric`
- **Two compute pipelines refused by the original profile** (WaveSize(64) on a 32-lane card):
  `alphaResolve:CS_AlphTransmissionPrefilterMip` (`2da4beb386509b77`, groups of
  256) and `02384a60fda6f2d0` (groups of 128). They read and write LDS in a lane
  branch. The paired wave32 experiment below extends `widen` beyond groups
  of 64 threads.

## Paired wave32 experiment

`VICTORY_WAVE_WIDE=last` with `VICTORY_WAVE_PAIRS=1` lets waves in a
multi-wave group synchronize in pairs. The implementation and the test of two
waves taking different loop paths come from foxhound via VIctory-NVIDIA.
The Arc profile leaves the experiment off. [Pair synchronization](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/4f4970974ff6ac910735c407a93310f6c3b92f5e) · [LDS and synchronization costs](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/89cfae291b395edefc72fb1f355b1a15cfd003ac)

On the Arc B580 with driver `32.0.101.9175`, the 128-thread
`CS_DefragHeap_ComputeRelocations` (`02384a60fda6f2d0`) emitted wave32 DXIL,
created a compute pipeline and ran in the title. In a targeted sample of
24 shaders, the card accepted 23 pipelines with the option and 22 without
it. The 256-thread `CS_AlphTransmissionPrefilterMip` remains refused. Its
widened form could not resolve a descriptor on the sample at `0x4d0`.

With the D3D12 debug layer on, the comparison buffer fix removed message
538 and the ambient pass descriptor fix removed message 646 once the
ambient passes ran. Three runs still ended with GPU page faults and exit
code `0x887A0005`. DRED marked an indirect shadow-map draw with
`MS_VS_Depth` (`7972997d15fd9e69`) and `PS_LinearDepthOpaque`
(`9f14b72117e2abec`) in each run. This reproduced at 1080p with pairs and
at 720p with and without pairs. The earlier 1080p run with only the buffer
fix reached the opening room, still showed the tiled strip and ran around
2 FPS with the debug layer on. The 720p run with pairs off had a warm
pipeline cache and logged about 2.7–3.7 FPS in the first heavy scene before
the page fault.

At 720p with pairs on and `VICTORY_SKIP_PIPELINES=7972997d15fd9e69`, the
diagnostics build with the debug layer off reached the opening room and
ran for the full 195-second test without device removal. In samples with
at least 4,000 draws and no pipeline compilation pending, it averaged
about 2.6 FPS. The switch omits the shadow-map draws using that mesh
shader, with an effect on shadows. The visual artifact needs a comparison
of matching frames to determine whether it changed.

After building the diagnostics executable, use `-Altro
@{VICTORY_WAVE_PAIRS='1'}` with `-Profilo Qualita` to enable the experiment.

## Performance notes

The standalone `v_readfirstlane_b32` experiment is enabled with
`VICTORY_STANDALONE_FIRST_LANE=1`. A 64-thread test on the B580 formerly
returned `1` for lanes 0–31 and `33` for lanes 32–63. With the experiment
enabled all 64 lanes returned the console wave's first value, `1`. The
extra exchange is limited to groups of one console wave where all threads
reach the read. The profile leaves this experiment off. The fix was
verified in a synthetic GPU test and has not been measured in gameplay.

### Fluido profile on Arc B580

The 720p Series X profile keeps the title's default internal scale. It omits
the shadow-map mesh draw above and the measured strand simulation and drawing
pipelines. In a warm run the strand-heavy list alone took about 40–44 ms per
frame. The shared clear in that list remains enabled. The idea of omitting
strand passes comes from Belobug. [Belobug shader filter](https://github.com/Belobug/VIctory-Belobug-AMD/blob/64e7c9f1d35f59308fc71746739ed73639505b96/crates/victory-gpu/src/pipeline.rs#L74-L113)

On 2026-11-28, driver `32.0.101.9175`, the warm 720p cell run completed
225 seconds before the benchmark stopped it. Both CPU switches alternated
every 10 seconds while the strand and shadow omissions stayed active.
The median of the three comparable phase medians (phases 8–19, roughly
4,700–4,950 draws/frame) was 330.1 ms with both switches off, 317.5 ms with
priority alone, 314.9 ms with parallel merging alone and 311.1 ms with both.
The priority change comes from Indy2l's NVIDIA implementation. [Helper scheduling](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/80c70b719f2cd0c21d7acbb2b19caccc469b43ba)

The 50% internal-scale trial produced no established gain. It reached a
different draw workload from the reference. Neptune's post-writer indirect
sanitizer is a candidate for reducing repeated GPU barriers. ArcLab needs
ordered write tracking and must keep its list budget and mesh bounds during
such a port. [Neptune indirect arguments](https://github.com/zm0kiemedia/Neptune_VI/commit/09222fa762121838e6745ad224420b871af04b4a)

`scripts/arclab.ps1 -Profilo Fluido -SoloPrepara -ScaldaPipelinePrima -Game
<executable>` prepares the shaders and the recorded, used pipelines for the
selected Arc adapter. Use the same `-BaseDati` and profile at launch. Pipeline
preparation uses a book from an earlier run. Shader preparation can start
with an empty cache and fails if the selected D3D12 device cannot open.

- The GPU time is the limit at 1080p: 130-250 ms a frame. Per-pass timing on
  the B580 has not been taken yet.
- 163 indirect records a frame are still clamped by a dispatch of ours
  between two full waits; Neptune_VI's "sanitize once after the writer"
  (`VICTORY_CLAMP_AFTER_WRITER`) removes those; not ported (it needs per-list
  write tracking this branch lacks).
- The console CPU instructions Intel lacks are patched or emulated about once
  a second: no cost worth chasing.

## Tools that helped

- `victory translate --warm <file of hashes>` translates only those shaders;
  with `VICTORY_HOST_WAVE=32` and `VICTORY_WAVE_WHY=1` it prints why a program
  keeps 64-lane waves.
- `victory translate --list` on everything, with and without a switch, and a
  diff of the emitted hashes: which programs a switch changes.
- `llvm-symbolizer --obj=target\diag\victory.exe` (VS 2022's LLVM) on the
  stack lines of an exception in the log.
- `dxc -dumpbin` on a cached translation (the container starts at `DXBC`).
