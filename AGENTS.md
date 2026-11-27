# Repository workflow

- Preserve the Belobug history and credit upstream changes.
- Keep Intel experiments in an Arc profile until hardware results support a default change. Record the driver, scene, resolution, pipeline cache state, frame timings, and exit status.
- Follow [the asset policy](docs/asset-policy.md). Keep game files, captures, caches, local settings, binaries, and unsanitized logs outside the repository.
- Validate modified launchers with PowerShell and run the repository policy check before publishing. Use separate worktrees or branches for parallel changes.
