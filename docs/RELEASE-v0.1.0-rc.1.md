# v0.1.0-rc.1 — Release candidate

This is a prerelease on `release/v0.1.0-rc.1` for local validation. **It is not merged into `main`.** Please test it on a disposable/new project first; do not use it on the only copy of important project memory.

## Download

Download `loom-windows-<hash>.zip` and its matching `.zip.sha256` from the [v0.1.0-rc.1 GitHub prerelease](https://github.com/1466109846/agent-loom/releases/tag/v0.1.0-rc.1). Verify the checksum before extracting; it detects transfer corruption and is not a code signature. Follow the quickstart included in the archive.

## What's included

- `loom.exe`: a single Windows x64 executable containing both the Loom CLI and MCP stdio server.
- `LICENSE`: MIT.
- `WINDOWS-QUICKSTART.md`: download verification, extraction, first project and first memory.
- `MCP-SETUP.md`: ZCode, Claude Code and Codex configuration and verification.

The ZIP and its `.sha256` sidecar are attached to this prerelease. Verify the archive hash before extraction. The sidecar detects transfer corruption; it is not a code signature.

## Verify locally

1. Follow `WINDOWS-QUICKSTART.md` to hash-check and extract the ZIP.
2. Create a disposable project, run `init`, `index`, then check `stack` and an anchored-memory `recall`.
3. Configure an MCP client using `MCP-SETUP.md`; call `resume`, verify project identity, and call `stack`.
4. Report any failure against this prerelease tag and ZIP SHA. Once local validation is complete, the branch can be merged into `main` and a stable release can follow.

The development environment tested Windows x64. Other Windows versions/architectures and other hosts are not claimed verified by this prerelease.
