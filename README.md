# VIctory ArcLab

VIctory ArcLab is an Intel Arc B580 test fork of [Belobug's VIctory](https://github.com/Belobug/VIctory-Belobug-AMD). It keeps the Windows compatibility layer and adds repeatable Arc profiles for lower rendering cost and easier crash diagnosis.

## Current status

Experimental. The game can enter the world on the Arc B580, and D3D12 device removal still interrupts gameplay.

These short tests used one Intel Arc B580 12 GB with Windows driver 32.0.101.9175 and Belobug commit [4eb6cfd](https://github.com/Belobug/VIctory-Belobug-AMD/commit/4eb6cfdf9e61cb112f1f811344ec0dd309eddd6c). Samples below cover the transition into the world and contain at least 500 draw calls per frame. They come from one run per profile, with variation in the rendered workload.

| Profile | Measured FPS | Outcome |
| --- | ---: | --- |
| Minimum, Series S, 720p, short waits | 1.6–1.9 | Device removal after 97 seconds |
| Minimum, Series S, 720p, standard waits | 0.9–1.7 | Device removal after 92 seconds |
| Reference, Series X, 1080p | 0.5–1.6 in the heavier samples | Device removal after 149 seconds |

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
| `-AtteseStandard` | Restores standard waits in the minimum profile for comparison. |
| `-PreparaShader` | Translates shaders from the supplied executable and local shader archive before launch. |
| `-ScaldaPipelinePrima` | Prepares pipelines recorded by previous runs before launch. |
| `-DiagnosticaGpu` | Captures detailed D3D12 device-removal diagnostics in the launch log. |

## Contributing

Keep performance comparisons on the same driver, build and scene. Include the console profile, output and render scale, whether the cache was warm, FPS or frame times, and any device-removal reason. Share sanitized excerpts and see [AGENTS.md](AGENTS.md) for the shared workflow.

Credit goes to [Belobug and contributors](https://github.com/Belobug/VIctory-Belobug-AMD/blob/4eb6cfdf9e61cb112f1f811344ec0dd309eddd6c/README.md), [avatarmanz](https://github.com/avatarmanz/VIctory-7900XTX), and [Marvisak and upstream VIctory contributors](https://github.com/Marvisak/VIctory). See [LICENSE](LICENSE) and the [repository asset policy](docs/asset-policy.md).
