# VIctory ArcLab

VIctory ArcLab is an Intel Arc B580 test fork of [Belobug's VIctory](https://github.com/Belobug/VIctory-Belobug-AMD). It keeps the Windows compatibility layer and adds repeatable Arc profiles for lower rendering cost and easier crash diagnosis.

## Current status

The full state of the B580 work (what was measured, what was ruled out, the switches added and the open problems) is in [docs/arc-b580-status.md](docs/arc-b580-status.md).

Experimental. The game can enter the world on the Arc B580, and D3D12 device removal still interrupts gameplay.

These short tests used one Intel Arc B580 12 GB with Windows driver 32.0.101.9175 and Belobug commit [4eb6cfd](https://github.com/Belobug/VIctory-Belobug-AMD/commit/4eb6cfdf9e61cb112f1f811344ec0dd309eddd6c). Samples below cover the transition into the world and contain at least 500 draw calls per frame. They come from one run per profile, with variation in the rendered workload.

| Profile | Measured FPS | Outcome |
| --- | ---: | --- |
| Minimum, Series S, 720p, short waits | 1.6–1.9 | Device removal after 97 seconds |
| Minimum, Series S, 720p, standard waits | 0.9–1.7 | Device removal after 92 seconds |
| Reference, Series X, 1080p | 0.5–1.6 in the heavier samples | Device removal after 149 seconds |

Later runs on 2026-11-27, same card and driver, `TdrDelay` raised to 10 s, uncapped frame interval (`-IntervalloMs 0`), one run each:

| Profile | Measured FPS | Outcome |
| --- | ---: | --- |
| Minimum, warmed pipelines | 2.4–2.8 | Card stopped 3.3 s in an alias copy, device removal after 49 seconds |
| Fast (`-Profilo Veloce`) with Belobug's relay and card steps | — | A dispatch stopped 11.5 s before the world loaded |
| Fast without relay and card steps | 3.9 | Card stopped 11.3 s in an alias copy |
| Fast, `VICTORY_PORT_DESCRIPTORS=0` | 3.4 | Card stopped 20 s in an alias copy (R32_UINT read as R9G9B9E5_SHAREDEXP) |
| Fast, also `VICTORY_ALIAS_COPY=0` | 2.5–3.4 | Page fault in a shadow-map mesh draw after 104 seconds |
| Same | 2–10.7, 3.1 on average, 337 ms/frame (173 on the GPU) | No device removal in 558 seconds (about 440 in the world); lighting wrong, black squares |
| Fast, `VICTORY_ALIAS_COMPUTE=1` (two runs) | — | Card stopped 11–13 s in the copy into R9G9B9E5 after the shader, about 52 seconds in |
| Fast, `VICTORY_ALIAS_FLOAT=1` (the current fast profile) | 3.5 | No stop in an alias copy; page fault in a shadow-map mesh draw after 56 seconds |
| Same, `VICTORY_TEXTURE_SWEEP=0` | 3.5 | Same page fault after 63 seconds |
| Same, `VICTORY_TEXTURE_POOL=0` | — | Same page fault after 89 seconds |
| Same, `VICTORY_D3D12_DEBUG=1` | 2.4 | No debug layer error; same page fault after 421 seconds |

With `VICTORY_ALIAS_FLOAT=1` the R9G9B9E5_SHAREDEXP views the title placed show R16G16B16A16_FLOAT textures a compute shader decodes into, and no texture is copied in or out of that format. The remaining device removal is a page fault during shadow-map mesh draws (D16, 256x256 or 768x768), at addresses near `0xffff80002b000000` that no known copy holds; the driver gives no allocation list for it. Lighting is still wrong in places and black squares remain. About 550 draws a frame still have no host pipeline.

The minimum profile requests 720p output and a 50% internal render scale. It uses Belobug's constant memory, descriptor and write-tracking changes. Short waits cap ordinary pipeline waits at 60 ms and enable non-blocking texture refresh. Draws whose pipelines are still compiling can be omitted. Both profiles keep the ray-tracing structure builder off.

## Build and run

On Windows, use the Visual Studio 2022 x64 developer shell with the Desktop development with C++ workload, Windows SDK and Rustup. The repository pins the Rust toolchain. Supply your own supported Xbox Series title files and executable.

~~~powershell
cargo build --locked --profile diag -p victory --features diagnostics
.\scripts\arclab.ps1 -Game 'D:\path\to\game.exe'
~~~

The launcher selects the B580 and stores its cache, settings, saves and logs under `%LOCALAPPDATA%\VIctory-ArcLab`. Use `-BaseDati` for a separate test directory. The default profile is `Minimo`.

| Option | Effect |
| --- | --- |
| `-Profilo Riferimento` | Selects the Series X 1080p reference profile. |
| `-Profilo Veloce` | The minimum profile plus Belobug's CPU-side settings, without the alias copy and renderer port 2. |
| `-Profilo Fluido` | Series X at 720p, parallel copy-back merging and higher submission-helper priority. Omits the tested strand and shadow-map passes. |
| `-IntervalloMs <ms>` | Sets `VICTORY_FRAME_INTERVAL_MS` (0: no frame limit). |
| `-Altro @{VICTORY_X='1'}` | Applies other `VICTORY_*` settings last, to compare one switch at a time. |
| `-AtteseStandard` | Restores standard waits in the minimum profile for comparison. |
| `-PreparaShader` | Translates shaders from the supplied executable and local shader archive before launch. |
| `-SoloPrepara` | Builds the shader cache for the selected D3D12 adapter and exits. Add `-ScaldaPipelinePrima` to also build pipelines recorded by earlier runs. |
| `-ScaldaPipelinePrima` | Prepares pipelines recorded by previous runs before launch. |
| `-DiagnosticaGpu` | Captures detailed D3D12 device-removal diagnostics in the launch log. |

## Contributing

Keep performance comparisons on the same driver, build and scene. Include the console profile, output and render scale, whether the cache was warm, FPS or frame times, and any device-removal reason. Share sanitized excerpts and see [AGENTS.md](AGENTS.md) for the shared workflow.

Credit goes to [Belobug and contributors](https://github.com/Belobug/VIctory-Belobug-AMD/blob/4eb6cfdf9e61cb112f1f811344ec0dd309eddd6c/README.md), [avatarmanz](https://github.com/avatarmanz/VIctory-7900XTX), and [Marvisak and upstream VIctory contributors](https://github.com/Marvisak/VIctory). See [LICENSE](LICENSE) and the [repository asset policy](docs/asset-policy.md).
