# Plumed fork instructions

Rules and processes from the Plumed maintainer. Architecture notes live in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Set up with Claude Code.

## 1. What this fork is

Plumed (https://github.com/PlumedOrg/Plumed, frontend constants in `src/utils/plumed-links.ts`) is a fork of [Murmure](https://github.com/Kieirra/murmure) for **French medical dictation**. It ports the medical mode of ParakeetWeb ([live](http://parakeetweb.olicorne.org/?mode=med), [code](https://github.com/thiswillbeyourgithub/parakeet_web), usually checked out in `../parakeet_web`) into a desktop app that dictates into any application.

Why a fork: [Kieirra/murmure#498](https://github.com/Kieirra/murmure/issues/498) (upstream prefers huge rule lists, ~30,000 regexes, and medical post-processing to live in a fork). Stay as close to upstream as possible and upstream anything generic.

## 2. Mandatory at the start of every session: check upstream

**Last checked upstream commit:** `5f3ff05` (docs: move inner exe signing from backlog to roadmap). Taken since `8ad2363`: overlay shown once the microphone is open (1b74eff), F21-F24 shortcut keys (37a74bb, code only: its docs are upstream's deleted mkdocs site).
**Date of check:** 2026-11-27

1. `git fetch upstream` (remote `upstream` = `https://github.com/Kieirra/murmure.git`; add it if missing).
2. `git log --oneline <last checked commit>..upstream/main`.
3. Summarize the commits to the user with a merge/skip recommendation each, flagging those touching files our feature branches modify.
4. After approval, merge (section 4). Default: merge everything. To skip a commit, merge anyway then `git revert` it, so history stays mergeable.
5. Update hash, subject and date above and commit (`docs(fork): update last checked upstream commit`). Update the date even when nothing is new.

## 3. Minimal-diff rules (keep upstream merges painless)

- Prefer **adding new files/modules** over editing upstream ones; hook them in with the smallest change (one import, one call, one config entry).
- Never reformat, reorder, rename or "clean up" upstream code we don't need to change.
- Upstream's `GUIDELINES.md` and `CONTRIBUTING.md` are folded into section 7 and deleted, and `AGENTS.md` is only a pointer to this file: keep that on merges (take upstream's useful changes into section 7). Never edit other upstream docs except `README.md` (fully ours). Fork docs go in fork-specific files.
- Upstream's mkdocs site (`docs/`, `mkdocs.yml`, `overrides/`, `docs.yml` workflow) is deleted (it documents Murmure); keep the deletion on merges. User docs will live on plumed.fr; medical features are documented in the README.
- plumed.fr (`website/`) shows a site version in every page footer (`website/src/site-version.ts`): the count of commits touching `website/` or `PRIVACY_POLICY.md`, so it bumps by itself; nothing to edit by hand. `website/build.sh` computes it on the VPS (no git in its Node container).
- Large data (regex lists, phrase lists) goes in its own files, never inlined in upstream sources.
- Generic improvements must be upstreamable as is: no medical-specific code mixed in.
- Exception to upstream's "no persistence" rule: only when the user opted in to anonymous usage statistics, aggregated counters (sums, buckets, error counts, never text or per-dictation records) and a random id are persisted in `telemetry.json` (app data folder). Opting out deletes it. Anything sent must stay on the allowlist tested in `src-tauri/src/telemetry/payload.rs`.

## 4. Branching model

Branches only with the user's approval. **Never open a pull request upstream**: the user does that by hand.

- `medmain`: default, released branch = upstream + fork meta files + every finished feature merged in.
- `feat/<name>`: **one feature per branch**, branched from the last synced upstream commit (not `medmain`), so `git diff upstream/main...feat/<name>` shows only that feature. Merge into `medmain` with `git merge --no-ff`. A feature depending on another branches from its parent feature branch (note it in the table).
- Syncing: `git merge upstream/main` into `medmain` (never rebase `medmain`, it is published). Unmerged feature branches: rebase onto `upstream/main` (or merge if shared).
- `git config rerere.enabled true` is set locally.
- Recurring conflicts: `README.md` and version fields (section 5): always keep ours.

### Feature tracking

Update when a branch is created, merged or proposed upstream. "fork only" = upstream PR not planned.

| Feature | Branch | Status |
| --- | --- | --- |
| UltiMed as default model (downloaded on first launch, see "Speech models"; `scripts/fetch-ultimed-model.sh` for dev) | `feat/ultimed-model` | merged, fork only |
| Regex engine with lookarounds | `feat/regex-engine` | not needed (the only lookbehind, title exclusions, is handled in code) |
| Compile regex once | `feat/regex-compile-once` | merged, not planned upstream (see #498) |
| Medical regex list + dictation rules (`dictation_rules.csv`, read by `medical/dictation_rules.rs`) seeded as default user rules | `feat/medical-regex` | merged, fork only |
| Hybrid phrase boosting (upstream boost for the dictionary, ParakeetWeb trie for phrase lists, larger bonus wins) | `feat/phrase-boosting` (from `medmain`) | merged |
| French medical phrase list (armed at model load, ~2 s trie build) | `feat/medical-phrase-list` (depends on `feat/phrase-boosting`) | merged |
| Branding (name, purple theme, credits, "100 % local" card, identifier, updater, winget; icon and extra toggles TODO) | `feat/branding` (from `medmain`) | merged, in progress |
| Context for short dictations (under 2 s or at most 3 words: re-transcribed behind last 10 s of previous audio + 2 s silence, keep words after the gap; RAM only, 5 min expiry; live sessions only; setting on by default; bench `short_context::tests::bench_short_context`) | `feat/branding` | merged, fork only |
| Remote microphone "PhoneMic" (internal ids `remote_mic_*`; relay and phone page in `PhoneMic_server/`, HTTPS long-poll, E2E crypto pinned by `protocol/test-vectors.json`, pairing code confirmed on desktop; off by default, never exported) | `feat/branding` | alpha (`remote_mic::e2e::relay_e2e` passes with `PLUMED_RELAY_E2E_URL`; real phone pending, Safari untested), fork only |
| TDT beam search for final transcriptions (MAES width 5; preview stays greedy) | `feat/branding` | merged, fork only |
| Give freed heap memory back on Linux glibc (`malloc_trim`, Kieirra/murmure#530) | `feat/malloc-trim` (from upstream `8ad2363`) | merged; upstream PR to open by the author (rebase onto `upstream/main` first); meeting hook is fork only |

Removed upstream features (deliberate exception to minimal-diff, for local-first security): local HTTP API, Command mode, Prompt mode (LLM Connect, Ollama, remote LLMs, keyring API key, SmartMic LLM/translation modes, LLM and command wake words), SmartMic (LAN HTTPS/WebSocket phone mic, `build:smartmic`, its settings, export category, telemetry flag; replaced by PhoneMic), Voice mode (wake word, page, shortcut, `--voice-mode`, settings, export category, telemetry flag, overlay mode flash), and the "Getting started" checklist (`onboarding` key). Startup prompts and Wayland help cards in `src/features/onboarding/` stay. Old settings and `.murmure` files with `smartmic_*`, `wake_word_*`, `silence_timeout_ms`, `voice_mode_toggle_shortcut`, `onboarding` keys or `smartmic`/`voice_mode` categories still load (keys ignored). Network or text-leaving features are deleted outright, not hidden. On merges, keep them deleted. Exception: a local transcription API was later re-added as a Plumed-owned module (`src-tauri/src/local_api/`, off by default, 127.0.0.1 only, bearer key, Origin and Host checks, new `local_api_*` setting keys); do not merge upstream's HTTP API code into it.

## 5. Versioning

Own semver, independent of upstream, from `0.1.0`; betas as `0.2.0-beta.1` (`beta.1` < `beta.2` < `0.2.0`). Every release must bump it (the updater compares with `latest.json`). It must be identical in `package.json`, `src-tauri/Cargo.toml` (+ `Cargo.lock`) and `src-tauri/tauri.conf.json`; keep ours on merge conflicts. Upstream's version is not tracked (section 2 records the last merged commit).

WiX MSI only accepts numeric pre-releases, so `build-windows.yml` builds NSIS only when the version contains `-`. The NSIS `-setup.exe` is the main Windows installer (no admin rights; `latest.json` and winget use it). Both installers are in French (`languages: ["French"]` for NSIS, `language: "fr-FR"` for WiX in `tauri.conf.json`).

## 6. Releases

Identity: identifier `org.olicorne.plumed`, product `Plumed`, binary `plumed` (`mainBinaryName`), so it installs next to Murmure: Linux package `plumed`, `/usr/bin/plumed`, resources, ONNX Runtime and pacman marker in `/usr/lib/Plumed/` (rpath set in `build-linux.yml`), release files `Plumed_*`. Upstream crate names (`murmure`, `murmure_lib`) and the `.murmure` format are kept.

ONNX Runtime: `ort` pinned at `2.0.0-rc.15` (ONNX Runtime 1.31.0); sessions share one telemetry-off environment (`ort_environment` in `engine/engine.rs`).
- Linux CI (`build-linux.yml`): `libonnxruntime.so` from Microsoft's official GitHub release tarball `onnxruntime-linux-x64-1.31.0.tgz` (SHA-256 pinned). The NuGet package served instead while `github.com/microsoft/onnxruntime` returned 404 (2026-11 to 2026-12-07).
- Windows and Apple Silicon: `ort`'s `download-binaries`.
- Intel Mac: compiles v1.31.0 from source, unpatched (neither NuGet nor the GitHub release has an `osx-x64` build; old Microsoft builds have AVX-VNNI in AVX2 kernels). Its VNNI detector is calibrated on Microsoft's 1.23.2 NuGet build (SHA-256 pinned). Source fetched from `microsoft/onnxruntime` (404 from 2026-11 to 2026-12-07, back since with the same `v1.31.0` commit), else from our backup fork `PlumedOrg/onnxruntime-backup` (tag `v1.31.0-msft-402979ac`), pinned to commit `402979ac1bef89dcd55add41eaa7277c407599eb` (the one in the 1.31.0 nuspec) and tree `6ebffa882d87ca25e05568f369892e4036124e14`, both checked by the step. Never bump through the backup (take commits from Microsoft's nuspec).
- To bump: version + checksum in `build-linux.yml`, version + commit + tree in `build-macos-intel.yml` (and push a matching tag to the backup fork).

Auto-updater (`src-tauri/src/app_update.rs`; key and stable endpoint in `plugins.updater` of `tauri.conf.json`): Rust does check and install via `updater_builder().endpoints(...)`; automatic checks (app and medical rules) run in `daily_checks.rs`: at startup without waiting for the model, then daily (hourly wall-clock poll), GUI only (`lib.rs` returns before it for `serve` / `transcribe`, whose hidden window still loads the frontend, so the frontend must never check on mount). Frontend `update-checker.tsx` (sidebar button) and `app-update-dialog.tsx` (popup with the notes, Skip this version / Not now / Install) read `get_app_update_offer` + the `app-update-available` event, checks itself (`check_app_update`) only on a user channel change, and installs with `install_app_update`. Setting `app_update_channel` (Settings > Online, also `set_app_update_channel`; never exported):
- `stable` (default): `/releases/latest/download/latest.json` (skips pre-releases).
- `beta`: GitHub API, 10 newest releases; newest non-draft one with a `latest.json` asset wins.
- `disabled`: no automatic check; sidebar button checks stable on demand (otherwise the button only shows when an update exists).

Never downgrades (beta to stable waits for the next greater version). On any GitHub failure (network, timeout, HTTP error like a proxy 403) the check, the installer URL and failed installer downloads go through the relays in order (`models.plumed.fr`, then `models.plumed.olicorne.org` for networks blocking plumed.fr; `relay_bases()` in `model/download.rs`), whose `/releases/...` routes mirror GitHub minus `/PlumedOrg/Plumed` (`PhoneMic_server/protocol/src/releases.rs`, routes in `PhoneMic_server/README.md`). Medical and dictation rules updates use the same routes the same way (`medical/data_update.rs`). Safe because only installers with a valid minisign signature against `pubkey` install. `latest.json` itself is deliberately unsigned: whoever controls it (GitHub, the relay, a proxy) can at worst hide an update, since a lower or equal version is never installed.

Updater key one-time setup:
1. `pnpm tauri signer generate -w ~/.tauri/murmuremed.key` (password). Keep the private key out of the repo and backed up: losing it means installed copies can never update.
2. Paste `murmuremed.key.pub` content as `pubkey`.
3. GitHub Actions secrets: `TAURI_PRIVATE_KEY` = output of `base64 -w0 ~/.tauri/murmuremed.key` (workflows `base64 -d` it; raw content fails) and `TAURI_KEY_PASSWORD`.

Each release:
1. Bump the version (section 5).
2. Write the notes in `changelog/<version>/CHANGELOG.md`, starting with `# Plumed <version> (YYYY-MM-DD)`. The root `CHANGELOG.md` is only an index: never add notes there.
3. Run the `Release Plumed` workflow, create a GitHub release tagged with the version from its artifacts (betas like `0.2.0-beta.1` marked pre-release).
4. `python scripts/make-latest-json.py <artifacts folder>` and upload `latest.json` (installer URL + `.sig` per platform, format https://v2.tauri.app/plugin/updater/#static-json-file; workflows don't generate it). Its notes are the changelogs of this version and the older ones, newest first, up to the last 10 stable releases, betas of a listed release left out (`scripts/release_notes.py`), so the update dialog shows every version since the installed one; it refuses when this version's changelog is missing. Every release, beta included, needs it. It refuses when a platform's build is missing (still running, failed, cancelled); `--allow-missing` publishes without it. A platform missing from `latest.json` means "pending": the app reports no update there (not an error) until it is added.
5. Late platform (Claude Code): rerun its build on the release's commit, then `make-latest-json.py <its artifacts> --add-to <published latest.json>` merges it in; upload its files and the new `latest.json` with `gh release upload <version> --clobber`. The website's `releases/latest/download/...` link for that platform is a 404 until then.

`gh` commands need `-R PlumedOrg/Plumed` (or `GH_REPO=PlumedOrg/Plumed`): with no default repo set, gh falls back to the `upstream` remote and silently acts on Murmure (1.3.0's publish picked Murmure's latest release run that way).

Build durations for ETAs (1.2.0, November 2026, job start to end, waiting for a runner excluded): Linux 15 min, Windows 14 min, Apple Silicon 16 min, Intel macOS 21 to 29 min (it compiles ONNX Runtime; the rust cache makes the difference). The jobs run in parallel, so a full release takes about 30 min once every runner is acquired. The wait for a runner is not included: macOS Apple Silicon runners (`macos-15`) were often cancelled with "not acquired" and took hours and several reruns (`gh run rerun <id> --failed`, only once the run is completed).

Releases touching `PhoneMic_server/` (the relay has no backward compatibility on purpose, see `PhoneMic_server/protocol_details.md` section 0):
- Phone page only (`server/static/`): copy the previous page (from git) to `server/pages/<old PAGE_VERSION>/`, bump `PAGE_VERSION` in `protocol/src/page.rs`, update the checksum pin of its test. The relay serves every page under `/p/<version>/` and each Plumed links to and checks its own, so nobody is cut off: deploy the relay before publishing the app, any time before. Archived pages are kept forever (cheap, and protocol bumps empty them anyway).
- Protocol (`PROTOCOL_VERSION`): empty `server/pages/`, bump `PAGE_VERSION` too, regenerate the test vectors. Apps and relays on different protocols refuse each other, so build the release first without publishing, then publish it and deploy the relay back to back (the upstream author does both with one local script, since the deploy asks for an ssh passphrase).
- Anything else in `PhoneMic_server/`: deploy the relay whenever, as long as Plumed does not depend on the change.

Code signing: no Apple developer account ever, so macOS is unsigned, not notarized (users allow it in Privacy & Security or `xattr -dr com.apple.quarantine /Applications/Plumed.app`). Apple cert/DMG/notarization steps run only if `MACOS_CODESIGN_P12_B64` exists, else ad-hoc signing (`APPLE_SIGNING_IDENTITY=-`, required on Apple Silicon). Windows SignPath runs only if `SIGNPATH_API_TOKEN` exists, else unsigned (SmartScreen). The updater `.sig` is always made.

WinGet (`.github/workflows/publish-winget.yml`, id `Olicorne.Plumed`, NSIS only): runs on every published release but only updates an existing package in microsoft/winget-pkgs. Submit the first version by hand (`komac new` or `wingetcreate new`), then add secret `WINGET_TOKEN` (token allowed to open PRs on winget-pkgs).

## 7. Coding conventions

Inherited from upstream Murmure (its GUIDELINES.md and CONTRIBUTING.md, folded in here).

Principles: privacy first (no user data persisted beyond the last five transcriptions, except the opt-in statistics of section 3), no security compromise (no open CORS, no unsafe shortcut), clean and simple code (single responsibility, no duplication, no over-engineering), small focused commits and PRs (one concern each, no drive-by cleanups).

Frontend (React + TypeScript):
- Files and folders in kebab-case (`history-item.tsx`, `use-audio-recorder.ts`, `history.helpers.ts`); components in PascalCase, hooks `useCamelCase`, helpers camelCase.
- Feature-first: `src/features/<page>/<page>.tsx` entry, `<page>.helpers.ts`, `hooks/use-<hook>.ts`, `<sub-component>/<sub-component>.tsx`. Shared primitives in `src/components/`. No barrel files (`index.ts`): import the source file.
- Function components only (no `React.FC`, no classes); keep markup simple, logic in hooks or helpers.
- Styling: Tailwind and shadcn/ui only, icons from lucide-react, no other UI or CSS library, no component CSS files. Semantic HTML and ARIA labels on interactive elements.
- `interface` for object shapes and props (no `I` prefix), `type` for unions and derived types. `any` is forbidden; narrow `unknown` with guards.
- Explicit conditions: `if (items.length > 0)`, `if (value != null)`, never `if (items.length)`.

- Unit tests: vitest (`pnpm test`, config `vitest.config.ts`, node environment), files `<name>.test.ts` next to the code they test, for helpers and stores (pure logic). Component tests: `<name>.test.tsx` with `@testing-library/react`, opting in to jsdom with `// @vitest-environment jsdom` on their first line; mock Tauri (`@tauri-apps/api/core`), `@/i18n` and the hooks that call the backend, and assert what the user sees (text, roles, the classes a past bug was about). A bug in a component comes with one. Run by the pre-push hook.

Backend (Rust):
- Rust API naming (snake_case, PascalCase types, UPPER_SNAKE_CASE constants).
- One feature = one directory: `mod.rs` only re-exports, entry file named after the directory (`audio/audio.rs`), helpers in `helpers.rs`, types in `types.rs`. `main.rs` minimal, setup in `lib.rs`.
- Fallible functions return `Result<T, E>`; `panic!` only for bugs. Prefer `match` over `if let`/`else if` chains on enums.
- `cargo fmt` and `cargo clippy` clean before committing; be sparing with new dependencies, run `cargo audit`.
- Known vulnerabilities, failing frontend tests and lint errors block pushes: `.githooks/pre-push` runs `cargo audit` (src-tauri, PhoneMic_server), `pnpm audit --prod` (app, `website/`), `pnpm test`, `pnpm lint` and the release script tests (`python -m unittest discover -s scripts -p 'test_*.py'`, stdlib only), about 15 s. ESLint's flat config ignores `--ext`, so `pnpm lint` also checks the JavaScript files (PhoneMic page with browser globals, `.mjs` scripts with Node globals); gitignored build folders and generated files are in its `ignores`. Set it up once per clone with `git config core.hooksPath .githooks` (needs `cargo install cargo-audit`). An advisory that cannot be fixed yet goes in `src-tauri/.cargo/audit.toml` (or `pnpm.auditConfig.ignoreGhsas`) with why it does not reach Plumed and the date it was checked; remove it once a dependency update brings the fix. Unmaintained, unsound and yanked warnings are shown but do not block.

Development setup: install the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), run `bash scripts/fetch-ultimed-model.sh` once (development builds use it while no model is downloaded), then `pnpm install` and `pnpm tauri dev`.

AI-assisted contributions are welcome, but the contributor answers for every line: understand it, challenge it, test it by hand. Untested, unreviewed AI output gets closed.

## 8. Other

- Backlog and tasks: `TODO.local.md` (gitignored, imported through `AGENTS.local.md`) is the single backlog, no ad-hoc note files. It goes stale fast, so:
  - Planning: when asked what to do next, or before starting a multi-step task, plan from its "Next" section and say which items the work covers.
  - Trust but verify: an item may already be done or obsolete. Check it against the code and `git log` before working on it or reporting it as open.
  - Upkeep, in the same session as the work: tick or remove an item once done (with what was done and the date), add every request the author queues or defers (date, harness, the author's decisions and reasons, enough context for a fresh session to start without this conversation), and record a decision that changes or cancels an item.
  - When a session ends with open follow-ups (a TODO left in code, a test to do on a device, a release step for the author), add them there too.
- Docs stay in sync with code: every code change updates the related documentation in the same commit, so nothing goes stale. This matters most for the PhoneMic protocol (`PhoneMic_server/protocol_details.md`, `PhoneMic_server/README.md`, `PhoneMic_server/protocol/`): any change to the wire format, handshake, crypto or relay routes must update them.
- Language: Plumed targets French users, so user-facing documentation (README, user docs, in-app text, PhoneMic server docs) is written in French. Code, code comments and markdown aimed at developers or coding agents (AGENTS*.md, docs/, changelog) stay in English.
- Machine-specific notes (testable OSes): `AGENTS.local.md` (gitignored), read it if present.
- Architecture and feature notes: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), included below.

---

I opted to put in the default Claude Code context the readme, privacy policy and architecture file so you never get them out of sync.

@AGENTS.local.md

@docs/ARCHITECTURE.md

@PRIVACY_POLICY.md

@README.md
