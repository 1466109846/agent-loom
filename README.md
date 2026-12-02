# <img src="docs/architecture/loom-mark.svg" alt="Loom woven mark" width="42" height="38" /> Loom

**[简体中文](README.zh-CN.md)**

Local project memory and dependency evidence for coding agents. One executable and one SQLite file per project; no server, no account, and no network for the core workflow.

Code tells an agent what exists. It rarely explains why a decision was made, which files a change will break, or where the last session stopped. So every session begins by rediscovering the project — and that rediscovery is paid for twice: in tokens spent reading the same files again, and in decisions re-derived or quietly reversed.

Loom keeps that knowledge next to the project and returns it in bounded answers:

- **Why it is like this** — decisions, constraints and hard-won lessons, anchored to the files they concern and flagged when those files change.
- **What depends on what** — referencing files with line numbers, separating definite evidence from likely candidates.
- **What to know before editing** — constraints, both dependency directions, file responsibilities, relevant lessons and known gaps in one call.
- **Where we stopped** — the unfinished task, its next step and where the evidence sits.
- **What has been agreed** — proposals stay inactive until a human confirms them; the confirmed set is delivered once per session.

It is a file-dependency graph, not a function call graph. Models are optional and off by default. Everything above works offline, from a local database and a rebuildable index.

![Loom product architecture: local project memory, structure snapshots, anchored recall, and optional models](docs/architecture/loom-product-structure.en.svg)

[Install](#install) · [Quick start](#try-it-in-a-project) · [Workflow](#workflow-and-feature-map) · [MCP client setup](doc/MCP/clients.md) · [Storage and models](#optional-storage-and-models) · [Evidence and limits](#evidence-and-current-limits)

## What it saves

| Repeated work it removes | What Loom returns instead | Recorded evidence |
|---|---|---|
| Searching and opening files to find who uses one | `impact` / `explain`: referencing files, line numbers, and definite versus possible | On a 606-file copy of a real project, unresolved references fell from 3,508 to 1,858; the 1,650 new links are all marked possible |
| Four separate lookups before touching a file (constraints, callers, file role, past incidents) | One `context` call, within one byte budget | Six fixed tasks: 4 requests reduced to 1 per task, all 31 required evidence items retained |
| Restating constraints and re-deriving decisions every session | Confirmed intents and pinned lessons in a capped opening | 800-byte opening and 2,000-byte `overview`, delivered once per session |
| Reconstructing an interrupted task from chat history | `resume`: task, next step, evidence location | Mechanism verified end to end; savings not measured |
| Re-identifying frameworks and declared dependencies | `stack`: supported manifest files, source paths, known name-based framework labels, and staleness | Added to this working tree; no real-project coverage or quality gain has been measured |
| Re-deciding what a file is for | `note`: a human-reviewed role tied to a source fingerprint | Mechanism verified; savings not measured |

Every answer has a hard cap: opening 800 bytes, `overview` 2,000, `context` 1,500 by default and 6,144 at most, and 1,500 for each `recall` / `resume` / `explain` / `impact` preview. A session pays a known amount instead of an open-ended file dump. These are UTF-8 byte budgets, not token counts; **direct token savings and answer-quality gains have not been measured.** The request reduction and retained-evidence results above are what the current evidence supports. See [evidence and current limits](#evidence-and-current-limits) and [design debt](docs/DESIGN.md#design-debt).

> CLI help, bundled `loom guide` instructions and human-readable command/tool output are currently Chinese. English memory content works unchanged. For English agent onboarding, use the prompt below and the [English MCP guide](doc/MCP/README.md).

## Install

### From source

Requires **Rust 1.89 or newer** (the declared minimum), Cargo and a native C/C++ compiler/linker. The workspace uses **Rust edition 2024** and bundles SQLite. Start at the root of the checkout containing this README; if you are reading it on a branch or tag, build that revision rather than an older default branch.

```bash
cargo install --path crates/loom-cli --locked
loom --version
loom context --help
```

The package is **`loom-cli`**; the installed executable is **`loom`**. Do not use `cargo install loom` for this repository. Ensure Cargo's binary directory is on `PATH`, or use the executable's absolute path.

For a build without installation, use `cargo build --release --locked -p loom-cli`; the result is `target/release/loom` (`loom.exe` on Windows). On Windows/MSVC, build in an x64 Developer PowerShell with Visual Studio C++ Build Tools and the Windows SDK loaded. A missing `kernel32.lib` (`LNK1181`) usually means that SDK or developer environment is missing.

The current download is the **`v0.1.0-rc.1` prerelease**, intended for local validation before merging this feature branch into `main`. Download the Windows ZIP and matching checksum from [GitHub Releases](https://github.com/1466109846/agent-loom/releases), then follow the [Windows download and installation guide](docs/WINDOWS-QUICKSTART.md) and bundled [MCP client setup guide](docs/MCP-SETUP.md). The ZIP contains one `loom.exe` used for both CLI and MCP stdio, the MIT license, and both guides. Core operation after installation is offline; downloading the package is not.

### Windows offline package

If you have a trusted, architecture-matching `loom-windows-*.zip` and its matching `.zip.sha256`, no Rust installation or `PATH` change is needed. Put that pair in a new directory containing no other ZIPs, then run PowerShell there:

```powershell
$zips = @(Get-ChildItem -LiteralPath . -File -Filter 'loom-windows-*.zip')
if ($zips.Count -ne 1) { throw 'Expected exactly one Loom ZIP.' }
$zip = $zips[0]
$hash = (Get-FileHash -LiteralPath $zip.FullName -Algorithm SHA256).Hash
$expected = (Get-Content -LiteralPath ($zip.FullName + '.sha256') -Raw -ErrorAction Stop).TrimEnd()
if ($expected -ine "$hash  $($zip.Name)") { throw 'Checksum or filename mismatch.' }
if (Test-Path -LiteralPath '.\loom-app') { throw 'Choose a new extraction directory.' }
Expand-Archive -LiteralPath $zip.FullName -DestinationPath '.\loom-app' -ErrorAction Stop
.\loom-app\loom.exe --help
.\loom-app\loom.exe context --help
```

A matching sidecar detects corruption; it is **not a publisher signature**. Establish trust in the package separately. If Windows reports a missing VC runtime, request a self-contained build rather than downloading individual DLLs. The [offline guide](docs/WINDOWS-QUICKSTART.md) covers download, first-run checks and MCP setup.

The examples below assume `loom` is on `PATH`. Otherwise substitute its absolute path; in PowerShell, invoke a quoted path with `&`.

## Try it in a project

Start in an **existing project's root**. Replace `src/store.ts` with a supported source file that actually exists in your project. The sample memory is troubleshooting guidance; replace it with a lesson or decision you want to retain.

```bash
cd /path/to/existing-project

loom --root . init
loom stats
loom index

loom remember GOTCHA "Check transaction lifetime before increasing timeouts" "When investigating lock contention, check transaction lifetime before raising timeouts; longer timeouts can hide the cause." --anchor src/store.ts
loom recall "transaction lifetime"

loom context src/store.ts --mode impact --question "transaction lifetime" --budget 3000
```

1. **Check identity first.** `init` and `stats` must show the same project ID and root. `stats` also shows the database location and size. Initialization creates the local `.loom/` metadata and database, not a hosted account.
2. **Check retrieval.** `recall` should return the saved title and its ID. `loom manage get <id>` retrieves the full record; do not save a second copy just to retrieve it.
3. **Use the context to plan the change.** Before altering retry behavior in `src/store.ts`, check which files reference it and on which lines. Use that evidence, confirmed constraints and anchored lessons to choose what to inspect or test. An empty list is not proof that the file is safe to delete.
4. **Refresh after editing.** Run `loom index` again, then repeat `context`. Use `--mode explain` for the opposite direction: the files `src/store.ts` itself references. Omitted evidence can be inspected with `loom context src/store.ts --mode impact --json`; JSON removes text-preview omissions, not traversal limits.

**Path rules:** `init` requires an explicit `--root`. After binding, commands run from a subdirectory find the nearest bound ancestor; file arguments remain relative to the **project root**, not the current directory. Outside the project, supply `--root /path/to/project`. Ordinary queries never initialize a database on your behalf.

```mermaid
flowchart LR
    agent["Agent in a workspace"] -->|stdio| loom["loom serve"]
    loom -->|bound and identity verified| db[("This project's SQLite database")]
    loom -->|not yet bound| guide["Only resume: first-time setup"]
```

An unbound workspace does not silently create a database. If a known database is missing or a project ID does not match, stop and check the binding rather than initializing a replacement.

Keep `.loom/` out of version control using `.gitignore` or the repository's local `.git/info/exclude`. It contains local knowledge, not just a disposable index. Use selective sharing when records need to leave the project.

## Workflow and feature map

| Need | Entry points | What matters |
|---|---|---|
| Preserve a decision or a hard-won lesson | `remember`, `recall`, `manage` | Recall before writing. Anchor records to files; relative paths and `path#symbol` recall anchored lessons. Saving is optional: do not duplicate facts recoverable from source/manifests. Explicit CLI `loom manage review-anchor` needs a fresh source digest and user confirmation; it leaves a review audit row and never changes memory text. |
| Understand the project stack | `stack`, `index` | `loom stack` reports languages and declared dependencies/frameworks from supported manifests with source paths and staleness checks; the text view lists at most 64 manifests and warns when later sources are not individually verified. Declarations are not runtime proof. |
| Plan a file change | `context`, `explain`, `impact`, `index` | Look upstream for dependencies or downstream for files that use the target. Refresh explicitly; distinguish static evidence, likely candidates and unresolved references. |
| Establish project constraints | `intent`, `overview` | Proposals are inactive until explicitly confirmed. Importance and pinning are not confirmation. |
| Describe a file's role | `note` | Roles have source-fingerprint baselines. Reindexing does not count as human review. |
| Continue interrupted work | MCP `resume`; `canvas` | Persist a goal, next step and evidence location. Recent memories are not a task list. |
| Inspect support or disagreement | `evidence pack`, MCP `evidence` | Only explicitly declared relationships count as support or conflict; similar wording is not proof. |
| Transfer selected knowledge | `share preview`, `share export`, `share import`; `import` | Review exact records and their digest. Incoming intents remain proposals. Legacy wiki import is not synchronization. |

`context` is read-only and does not save its question or call a model. Its default budget is **1,500 UTF-8 bytes**, adjustable up to **6,144**—not tokens. `--question` supplies space-separated memory keywords. Selection prioritizes file anchors, then keyword matches; a textual mention is not a verified file association.

### How to read structural results

Supported evidence covers Rust modules and some local references; JS/TS, JSX/TSX and Vue script imports; Python imports; Go packages and package-level names; Java imports and type names; and C/C++ includes. Vue templates, arbitrary runtime loading and precise symbol-level call graphs are outside that scope.

- `index` publishes an explicit snapshot. Queries do not refresh it or run a background watcher. Their live checks cover at most 32 involved source files, not the whole project, and cannot discover newly added files.
- Results separate definite evidence, likely relationships and ambiguity. A TypeScript alias or a literal dynamic import can yield a useful candidate without proving the runtime dependency. Default traversal is one hop, at most three.
- Git-managed projects follow repository ignore rules; `.loom/ignore` adds exclusions. Nested projects, directory links and dependency/cache environments are excluded. Files over 1 MiB, unreadable files, unsupported encodings and parse failures leave coverage gaps.
- “No relationship in this snapshot's managed scope” does not mean “no relationship in the current project.” Changed inputs, unresolved references, coverage gaps and retrieval limits remain part of the answer. Inspect them before acting; reindex when requested.

## Connect an agent through MCP

`loom serve` is a **stdio MCP server** launched by the client. It does not listen on a port. A process serves one project; each tool call resolves and verifies that project's identity and opens the database only for the call.

Register the executable with arguments `['serve']` when the client launches it in the project directory. If it launches elsewhere, use project-specific arguments `['--root', '/absolute/project/root', 'serve']`. **Do not hard-code one project's root in a user-wide configuration shared by all projects.**

- **[English MCP guide and quick workflow](doc/MCP/README.md)**
- **[MCP 中文指南](doc/MCP/README.zh-CN.md)**
- **[Client setup: ZCode, Claude Code, Codex, Pi and dsh](doc/MCP/clients.md)**

After connecting, call `resume` and verify the reported root and project ID. An unbound project exposes only `resume`, which directs the agent to `loom guide`; it creates nothing automatically. After explicit initialization, the same server exposes 18 tools. Reconnect if the client does not refresh its tool list. If a connection points at the wrong project, fix its root before reading or writing knowledge.

### Compact English instructions for `AGENTS.md` or `CLAUDE.md`

Add this to the instruction file your client actually reads; client registration is a separate step.

```markdown
## Project memory and structure: Loom

- Start with `resume`; verify the project ID/root. If no opening overview was delivered, call `overview` explicitly for confirmed goals and constraints.
- If unbound, follow `loom guide` to initialize the intended root and index it. Ask before changing client/host configuration. Bundled guides and output are currently Chinese.
- Before changing a file, call `context` with its root-relative target. Use mode=impact for files that reference it, or mode=explain for files it references. Preserve gaps, uncertainty and drift warnings in your conclusions.
- Run `index` after a batch of source changes, or when a query asks for it. A snapshot-scoped miss does not prove project-wide absence.
- Use `remember` optionally for reasons, root causes and lessons that source or dependency manifests cannot recover; do not duplicate those facts or force a memory for every task. `recall` accepts keywords and an exact relative anchor path or `path#symbol`. Track unfinished work with `canvas`.
- Use `stack` to inspect indexed languages and supported declared-dependency manifests; declarations are not proof of runtime use. Reindex explicitly when needed.
- After a source change, `manage get` shows an anchor's previous/current digest. Ask whether the lesson still applies; only after explicit approval, run `loom manage review-anchor <id> <path[#symbol]> --expected-sha <SHA256> --yes`. This audits old/new digests and time without changing memory text. Reads never confirm it; missing/unsafe files are refused.
- Ask for explicit approval before confirming/revoking/replacing intents, reviewing file roles, moving storage, enabling/changing models, importing/exporting or deleting knowledge.
- Never request secret values in chat or put them in command arguments or repository files. Direct the user to `loom config secret embedding` or `loom config secret rerank` when needed.
```

## Optional storage and models

### Put the database where it belongs

The default is `.loom/loom.db`. The project marker remains in `.loom/project.id`; an external database location is remembered in `.loom/database.path`. `loom stats` shows what is actually in use.

| Change | Command |
|---|---|
| Locate user configuration | `loom config path` |
| Choose a database for a new project | `loom --root . init --db /path/to/project.db` |
| Set the default parent directory for future projects | `loom config set storage.data_dir /path/to/loom-data` |
| Preview moving an existing project database | `loom db move /path/to/loom-data` |

After reviewing a move, add `--yes` to execute it. Loom copies and verifies the database before switching its location; an active connection can block the move. Keep the project marker even when storage is elsewhere. Avoid network shares and cloud-sync folders, and do not manually move a live SQLite database or its WAL/SHM files. For backup, stop active use and copy the database together with project metadata. See `loom guide storage` for relocation and recovery steps.

### Opt into model retrieval, per project

Core writing, keyword retrieval, structural queries, task recovery and evidence queries work without models. For optional hybrid `recall`, configure an embedding endpoint/model and, optionally, a compatible reranker using `loom guide models`. Embeddings use an OpenAI-compatible `/embeddings` endpoint; reranking requires the supported `/rerank` shape, not an arbitrary chat endpoint. Ollama can provide embeddings; local reranking needs a separate compatible service. `loom model pull` only downloads the local embedding model.

```bash
loom model test
loom semantic enable          # Preview destination, data scope and volume
# After reviewing and explicitly approving that preview:
loom semantic enable --yes
loom semantic status
```

Configuration is user-level; consent is project-level and bound to each service's scheme, host and port. Changing a destination requires renewed approval for that stage. Changing the embedding model invalidates its existing vectors. `loom semantic index` builds pending vectors; `loom semantic disable --yes` returns to keyword retrieval (`--purge` also removes vectors).

| Stage or entry point | Unavailable, disabled or unapproved behavior |
|---|---|
| Project hybrid `recall`: embeddings | Return keyword results and explain the unavailable stage when applicable; a model failure does not fail retrieval. |
| Project hybrid `recall`: reranking | Keep keyword/vector fusion order if reranking fails or its destination is not approved. Do not discard usable embeddings. |
| Empty-query `recall` | List recent records without any model request. |
| Separate `rerank` command/tool | Retain keyword order if its small-scope local model is unavailable. |
| Separate `semantic find` command / MCP `semantic` | Fall back to keywords **within the same explicitly allowed set**, never the whole database. |
| `extract` | Distinguish model unavailability from “no suggestions”; never write records or confirm an intent. |

The last three are independent, older, loopback-only enhancements—not aliases for hybrid `recall`. `LOOM_EMBED_MODEL` enables the title-only rerank/find paths (at most 12 titles); semantic find additionally requires per-record `semantic allow <id> --yes`. `LOOM_EXTRACT_MODEL` enables extraction from the text explicitly supplied for that call. Both are off by default; details are in the MCP guides.

Cloud model addresses must use HTTPS; plain HTTP is limited to loopback. Requests use public TLS roots, do not use system proxies, and are not retried or redirected. `loom model test` distinguishes configuration, connection, timeout, authentication and response-format failures.

### Know what can leave the machine

Hybrid retrieval sends redacted queries and active memory titles/bodies to the selected service, with at most 2,000 characters per memory and at most 24 reranking candidates. Embeddings stay in the project database. Loom does not separately attach source files, anchors, paths, project metadata, intents, file roles or tasks to those requests.

**That is not a guarantee about free text.** A query or memory can itself contain paths, project names, source snippets, personal details or confidential business content. Those can reach the model service as part of the text. Credential redaction targets common secret patterns; it is not a general confidentiality filter. Review the text, choose a local service, or leave models disabled.

Keep credentials out of conversations, command arguments and project files. Use `loom config secret embedding` / `loom config secret rerank` for non-echoed input, or reference a user-managed environment variable. For sharing, review every selected record before export; automatic filtering cannot decide whether prose is safe to publish.

## Evidence and current limits

The repository separates recorded results from product goals. See the [fixed evaluation](eval/README.md) and [acceptance record](docs/ACCEPTANCE.md) for inputs, versions, methods and retained reports.

| Recorded scope | Result and boundary |
|---|---|
| Three frozen source samples, 120 relationship labels, 38 questions | **36 questions passed; two existing failures remain.** The separate comparison passed 198 checks; that is not 38/38 question success. Rust positive-relation recall was 26/32 in its labeled sample. |
| Six file-change context tasks | All 31 required evidence items retained; four requests reduced to one per task. One task's text grew slightly. This measures delivery cost, not general answer quality or token savings. |
| Windows x64, latest-feature build, models off | Recorded idle `serve` working set: 10.98–11.24 MiB. The largest of the three samples (619 managed files) indexed in a five-run median of about 2.10 s, with 20.45 MiB peak working set. These are sample-specific measurements, not resource limits. |
| Current worktree: stack profile and anchor recall | Final release-build M01 passed all 4 checks after parser fixes; stdio listed 18 tools including `stack`. The ZCode-registered executable is still the older 17-tool build, so source protocol checks are not real-host rollout; evidence is linked from the acceptance record. |

The **historical rev8 full evaluation** recorded Python `from package import ...` resolving to the package rather than the expected submodule, and standalone `recall` missing a path found only in an anchor. The current M01 fixture passes on the final release build, but the full 38-question suite has not been rerun. The executable registered in ZCode is still the older 17-tool build; source-protocol checks are not a real-host rollout. Rust cross-crate references and external/standard-library classification also remain incomplete.

Model tests used local stub endpoints to verify protocol, sending scope and staged fallback; **real-model retrieval gains have not been established**. Similarity ranking has no relevance threshold, so a nearest result need not be useful. Windows development-machine package checks and ZCode tool calls have been exercised; clean-machine delivery, Linux/macOS distribution and other clients' full workflows still need their own evidence.

Result summaries and hashes are retained, but some historical per-question raw outputs were lost; the [evidence-retention note](eval/README.md#报告与原回答) states what can still be checked. Known gaps and the conditions for closing them are tracked in [design debt](docs/DESIGN.md#design-debt).

## Documentation

- [MCP guide — English](doc/MCP/README.md) / [简体中文](doc/MCP/README.zh-CN.md), including detailed tools and operational workflows
- [Client configuration](doc/MCP/clients.md)
- [Full Chinese usage guide](README.zh-CN.md) and [Windows offline guide](docs/WINDOWS-QUICKSTART.md)
- [Design](docs/DESIGN.md), [English architecture diagram](docs/architecture/loom-product-structure.en.svg), [中文架构图](docs/architecture/loom-product-structure.svg) and [roadmap](docs/plan/README.md)
- [Acceptance criteria and recorded verification](docs/ACCEPTANCE.md), [fixed evaluation](eval/README.md) and [known design debt](docs/DESIGN.md#design-debt)

## Latest changes

- **2026-12-03 — Pull-request CI and inline architecture:** Windows workspace checks run on PRs; GitHub auto-merge requires passing checks and human approval. The English architecture is rendered below this introduction, with the woven mark shared by both READMEs.
- **2026-12-02 — `v0.1.0-rc.1` prerelease:** Windows ZIP includes the CLI/MCP executable and setup guides. It stays separate from `main` until the protected PR’s checks and approval are satisfied; code-quality gains have not been measured.
- **2026-11-27 — Bilingual documentation:** a value-first English entry point, the preserved Chinese guide, and dedicated MCP documentation.
- **2026-11-26 — Assistant-led onboarding:** bundled guides and an unbound-server setup path.
- **2026-11-26 — Optional hybrid recall:** per-project embedding and reranking consent; keyword retrieval remains the default.

See [CHANGELOG.md](CHANGELOG.md) for the full history.

## License

[MIT](LICENSE).
