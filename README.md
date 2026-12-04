# SeedcrackerX

A native Starling Preview 7 port of SeedcrackerX 2.16.3 for Minecraft 26.3. It watches
loaded chunks, records structure anchors and biomes, and cracks the world seed
from the collected observations using the bundled worldgen engine.

## Build

The package is built by GitHub Actions. Run the `build seedcrackerx` workflow;
it checks out the pinned Starling and SeedFindersToolkit revisions, generates
the 26.3 worldgen data, and uploads `seedcrackerx.smod`.

## Install

1. Put `seedcrackerx.smod` in the instance's `sunrise-mods/` folder.
2. Enable native code in the launcher.
3. Start the game and use `/seedcracker` commands to inspect progress.

The config is written to `config/seedcracker.json`.
