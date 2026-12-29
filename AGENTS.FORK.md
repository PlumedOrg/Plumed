# Plumed fork instructions

Rules and processes from the Plumed maintainer; architecture in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Set up with Claude Code.

## 1. What this fork is

Plumed (https://github.com/PlumedOrg/Plumed, links in `src/utils/plumed-links.ts`) forks [Murmure](https://github.com/Kieirra/murmure) for **French medical dictation**, porting ParakeetWeb's medical mode ([live](http://parakeetweb.olicorne.org/?mode=med), [code](https://github.com/thiswillbeyourgithub/parakeet_web), usually in `../parakeet_web`) into a desktop app that dictates into any application. Upstream wants huge rule lists (~30,000 regexes) and medical post-processing in a fork ([Kieirra/murmure#498](https://github.com/Kieirra/murmure/issues/498)). Stay close to upstream; upstream anything generic.

## 2. Mandatory at the start of every session: check upstream

**Last checked upstream commit:** `b478a8c8` (fix(transcription): paste rule results that only contain punctuation (#545)).
**Date of check:** 2026-12-29

1. `git fetch upstream` (`https://github.com/Kieirra/murmure.git`; add the remote if missing), then `git log --oneline <last checked commit>..upstream/main`.
2. Summarize the commits with a merge/skip recommendation each, flagging those touching files our feature branches modify.
3. After approval, take only what Plumed should have: `git merge upstream/main` when every commit is worth it (section 4), else cherry-pick or port the useful ones and skip the rest. Diverging from upstream is fine: no re-merge with Murmure is planned.
4. Update hash, subject and date above, even when nothing is new, and commit (`docs(fork): update last checked upstream commit`).

## 3. Minimal-diff rules (keep upstream merges painless)

- Prefer **new files/modules** over editing upstream ones, hooked in with the smallest change (one import, call or config entry). Never reformat, reorder, rename or "clean up" upstream code we don't need to change.
- Keep on merges: upstream's `GUIDELINES.md` and `CONTRIBUTING.md` deleted (folded into section 7, take their useful changes there), `AGENTS.md` only a pointer here, upstream's Murmure mkdocs site (its `docs/` pages, `mkdocs.yml`, `overrides/`, `docs.yml` workflow) deleted. Edit no other upstream doc except `README.md` (ours). Fork docs go in fork-specific files; user docs on plumed.fr, medical features in the README.
- plumed.fr (`website/`) footer version (`website/src/site-version.ts`) = commits touching `website/` or `PRIVACY_POLICY.md`, computed by `website/build.sh` on the VPS: never edit by hand.
- Large data (regex, phrase lists) in its own files, never inlined in upstream sources.
- Generic improvements must be upstreamable as is: no medical code mixed in.
- Only exception to upstream's "no persistence" rule: with opted-in usage statistics, aggregated counters (never text or per-dictation records) and a random id persist in `telemetry.json`; opting out deletes it. Anything sent must stay on the allowlist tested in `src-tauri/src/telemetry/payload.rs`.

## 4. Branching model

Branches only with the user's approval. **Never open a pull request upstream** (the user does it).

- `medmain`: default, released branch = upstream + fork meta files + finished features.
- `feat/<name>`: **one feature per branch**, from the last synced upstream commit (not `medmain`), so `git diff upstream/main...feat/<name>` shows only it; merged into `medmain` with `git merge --no-ff`. A dependent feature branches from its parent (note it in the table).
- Sync (when merging, see section 2): `git merge upstream/main` into `medmain` (never rebase it, it is published); rebase unmerged feature branches onto `upstream/main` (merge if shared). `rerere` is enabled locally.
- Recurring conflicts: `README.md` and version fields (section 5): keep ours.

### Feature tracking

Update when a branch is created, merged or proposed upstream. "fork only" = no upstream PR planned. Details in docs/ARCHITECTURE.md.

| Feature | Branch | Status |
| --- | --- | --- |
| UltiMed as default model | `feat/ultimed-model` | merged, fork only |
| Regex engine with lookarounds | `feat/regex-engine` | not needed (lookbehind handled in code) |
| Compile regex once | `feat/regex-compile-once` | merged, not planned upstream (#498) |
| Medical regex list + dictation rules as default user rules | `feat/medical-regex` | merged, fork only |
| Hybrid phrase boosting | `feat/phrase-boosting` (from `medmain`) | merged |
| French medical phrase list | `feat/medical-phrase-list` (depends on `feat/phrase-boosting`) | merged |
| Branding (icon and extra toggles TODO) | `feat/branding` (from `medmain`) | merged, in progress |
| Context for short dictations | `feat/branding` | merged, fork only |
| PhoneMic (ids `remote_mic_*`) | `feat/branding` | alpha (real phone pending, Safari untested), fork only |
| TDT beam search for final transcriptions | `feat/branding` | merged, fork only |
| `malloc_trim` on Linux glibc (Kieirra/murmure#530) | `feat/malloc-trim` (from upstream `8ad2363`) | merged; upstream adopted it in the same `utils/memory.rs`, meeting and PhoneMic hooks fork only |

Removed upstream features (local-first security, exception to minimal diff; keep deleted on merges): local HTTP API, Command mode, Prompt mode (LLM Connect, Ollama, remote LLMs, keyring API key, SmartMic LLM/translation modes, LLM and command wake words), SmartMic (LAN phone mic, `build:smartmic`; replaced by PhoneMic), Voice mode (wake word, page, shortcut, `--voice-mode`, overlay flash), "Getting started" checklist (`onboarding` key), with their settings, export categories and telemetry flags. `src/features/onboarding/` startup prompts and Wayland cards stay. Old settings and `.murmure` files with `smartmic_*`, `wake_word_*`, `silence_timeout_ms`, `voice_mode_toggle_shortcut`, `onboarding` keys or `smartmic`/`voice_mode` categories still load (ignored). Network or text-leaving features are deleted, not hidden. Also not taken (author's choice, deleted front and back): auto-send Enter after a dictation (`SubmitKey`), the check-for-updates-on-launch setting (Plumed has its own update channel), the de/es/it/pt/pl UI languages, upstream's inner exe signing. Exception: the Plumed-owned local API `src-tauri/src/local_api/` (off by default, 127.0.0.1, bearer key, Origin/Host checks, `local_api_*` keys); never merge upstream's HTTP API code into it.

## 5. Versioning

Own semver, independent of upstream (betas `0.2.0-beta.1` < `beta.2` < `0.2.0`). Every release bumps it (the updater compares with `latest.json`), identical in `package.json`, `src-tauri/Cargo.toml` (+ `Cargo.lock`) and `src-tauri/tauri.conf.json`; keep ours on merge conflicts.

WiX MSI only accepts numeric pre-releases, so `build-windows.yml` builds NSIS only when the version contains `-`. The NSIS `-setup.exe` is the main Windows installer (no admin rights; `latest.json` and winget use it). Both installers are in French (NSIS `languages: ["French"]`, WiX `language: "fr-FR"` in `tauri.conf.json`).

## 6. Releases

Identity (installs next to Murmure): identifier `org.olicorne.plumed`, product `Plumed`, binary `plumed` (`mainBinaryName`), Linux package `plumed`, resources, ONNX Runtime and pacman marker in `/usr/lib/Plumed/` (rpath in `build-linux.yml`), release files `Plumed_*`. Upstream crate names (`murmure`, `murmure_lib`) and the `.murmure` format are kept.

ONNX Runtime: `ort` pinned at `=2.0.0-rc.11` on every target (a single pin: Cargo refuses two pre-releases of the same base version selected per target). rc.11 pairs with ONNX Runtime 1.23.2 (C API v23) but also loads newer runtimes (GetApi serves older API versions), which lets Linux and Windows keep 1.31.0. Telemetry is off via `ort::init().with_telemetry(false).commit()` in `init_ort()` (`engine/engine.rs`, behind a `Once`): it installs the global environment `Session::builder()` then uses, so no `Environment` is passed around. rc.11 has no `with_auto_device`; Plumed registers the CPU provider alone.
- macOS (both architectures, issue #9): ONNX Runtime 1.23.2, the last version whose binaries run on macOS 13.4 (>= 1.27 reference libc++ pmr symbols absent before macOS 14). Apple Silicon: `ort`'s `download-binaries` (pyke static build, minos 13.4 and zero pmr symbols verified). Intel (`build-macos-intel.yml`): compiles v1.23.2 from source (no `osx-x64` build in the GitHub release archives; old Microsoft builds have AVX-VNNI in AVX2 kernels, detected against the pinned 1.23.2 NuGet build). Source from `microsoft/onnxruntime`, else the backup fork `PlumedOrg/onnxruntime-backup` (tag `v1.23.2-msft-a83fc4d5`), pinned to commit `a83fc4d58cb48eb68890dd689f94f28288cf2278` (from the 1.23.2 nuspec) and tree `b5dda94ef2878d4682e18d1b0c5f150b09054f42`, both checked. `--apple_deploy_target` is a no-op for dylib builds, so the target is set with `CMAKE_OSX_DEPLOYMENT_TARGET=13.4` in `--cmake_extra_defines`, and the MLAS patch `.github/ort/0001-mlas-avx2-without-avxvnni.patch` is applied after the tree check. Both macOS workflows run a CI step that fails when the shipped binary's minimum macOS is above 13.4 or when it references `__ZNSt3__13pmr` symbols.
- Linux (`build-linux.yml`) and Windows (`build-windows.yml`): Microsoft's GitHub release archive (`onnxruntime-linux-x64-1.31.0.tgz`, `onnxruntime-win-x64-1.31.0.zip`), SHA-256 pinned, linked dynamically through `ORT_LIB_LOCATION` + `ORT_PREFER_DYNAMIC_LINK` (ort-sys's build script reads `ORT_LIB_LOCATION` first, before the `download-binaries` fallback). Windows ships `onnxruntime.dll` next to `plumed.exe` because `ort`'s static build needs AVX2 (crash `0xc000001d` on older CPUs); a CI step checks the exe imports it (`dumpbin /dependents`; starting without it proves nothing, Windows has its own in System32) and starts with it, also once installed by NSIS. Local dev builds without `ORT_LIB_LOCATION` get pyke's static 1.23.2 through `download-binaries`.
- To bump the macOS runtime: version + commit + tree in `build-macos-intel.yml`, push a matching tag to the backup fork, and bump the `ort` crate pin together (rc.11 pairs with 1.23.2). To bump the Linux/Windows runtime: version + checksum in `build-linux.yml` and `build-windows.yml`, after checking the pinned `ort` crate still loads it (newer runtimes serve older C API versions). Take the commit from Microsoft's nuspec, never bump through the backup.

Updater (internals in docs/ARCHITECTURE.md "App updates"): automatic checks (app and rules) run only in the GUI (`daily_checks.rs`; `lib.rs` returns before it for `serve` / `transcribe`, whose hidden window still loads the frontend, so the frontend must never check on mount). `latest.json` is deliberately unsigned: whoever controls it can at worst hide an update, since only minisign-signed installers of a greater version install.

Updater key one-time setup:
1. `pnpm tauri signer generate -w ~/.tauri/murmuremed.key` (password). Keep the private key out of the repo and backed up: losing it means installed copies can never update.
2. Paste `murmuremed.key.pub` content as `pubkey` (`plugins.updater` in `tauri.conf.json`).
3. GitHub Actions secrets: `TAURI_PRIVATE_KEY` = `base64 -w0 ~/.tauri/murmuremed.key` (workflows `base64 -d` it; raw content fails) and `TAURI_KEY_PASSWORD`.

Each release:
1. Bump the version (section 5). Policy keys or words added since the last release (`admin/policy_keys.rs`, `tests/fixtures/policy/`, the website's "Depuis" column) must carry this version.
2. Notes in `changelog/<version>/CHANGELOG.md`, starting with `# Plumed <version> (YYYY-MM-DD)`. The root `CHANGELOG.md` is only an index: never add notes there.
3. Run the `Release Plumed` workflow, create a GitHub release tagged with the version from its artifacts (betas marked pre-release).
4. `python scripts/make-latest-json.py <artifacts folder>`, upload `latest.json` (needed for every release, beta included; workflows don't generate it). Its notes are this version's and older changelogs, newest first, up to the last 10 stable releases (`scripts/release_notes.py`). It refuses when this version's changelog or a platform's build is missing (`--allow-missing` publishes without it; a platform missing from `latest.json` just gets no update until added).
5. Late platform: rerun its build on the release's commit, `make-latest-json.py <its artifacts> --add-to <published latest.json>`, then `gh release upload <version> --clobber` its files and the new `latest.json`. Its website `releases/latest/download/...` link 404s until then.

`gh` needs `-R PlumedOrg/Plumed` (or `GH_REPO=PlumedOrg/Plumed`): otherwise it falls back to the `upstream` remote and silently acts on Murmure.

Build durations for ETAs (once a runner is acquired, jobs in parallel): Linux 15 min, Windows 14 min, Apple Silicon 16 min, Intel macOS 21 to 29 min (compiles ONNX Runtime), so about 30 min in all. macOS runners (`macos-15`) are often cancelled as "not acquired" and can take hours of reruns (`gh run rerun <id> --failed`, only once the run is completed).

Releases touching `PhoneMic_server/` (no backward compatibility on purpose, `PhoneMic_server/protocol_details.md` section 0):
- Phone page only (`server/static/`): copy the previous page (from git) to `server/pages/<old PAGE_VERSION>/`, bump `PAGE_VERSION` in `protocol/src/page.rs`, update its test's checksum pin. The relay serves every page under `/p/<version>/` and each Plumed uses its own, so deploy the relay any time before publishing the app. Archived pages are kept.
- Protocol (`PROTOCOL_VERSION`): empty `server/pages/`, bump `PAGE_VERSION` too, regenerate the test vectors. Apps and relays on different protocols refuse each other: build the release without publishing, then publish and deploy the relay back to back.
- Anything else: deploy the relay whenever, as long as Plumed does not depend on the change.

Code signing: macOS signed with InterHop's Developer ID Application certificate (`Developer ID Application: InterHop (5R93G8Z22K)`, secrets `MACOS_CODESIGN_P12_B64`, `CERT_PASSWORD`, `MACOS_CODESIGN_IDENTITY`) and the DMG notarized and stapled (`APPLE_ID`, `APPLE_ID_PASSWORD`, `APPLE_TEAM_ID`); a release build without `MACOS_CODESIGN_P12_B64` fails (an ad-hoc signed build would void users' Accessibility grants); dry CI builds never sign. The certificate expires 2028-01-16: InterHop makes a new one from a new CSR, then rebuild the `.p12` and update the two certificate secrets. Windows SignPath runs only if `SIGNPATH_API_TOKEN` exists, else unsigned (SmartScreen). The updater `.sig` is always made.

WinGet (`.github/workflows/publish-winget.yml`, id `Olicorne.Plumed`, NSIS only): runs on every published release but only updates an existing package in microsoft/winget-pkgs (first version submitted by hand with `komac new`, secret `WINGET_TOKEN`).

## 7. Coding conventions

Inherited from upstream Murmure's GUIDELINES.md and CONTRIBUTING.md.

Principles: privacy first (no user data persisted beyond the last five transcriptions, except the opt-in statistics of section 3), no security compromise (no open CORS, no unsafe shortcut), simple code (single responsibility, no duplication, no over-engineering), small focused commits (no drive-by cleanups).

Frontend (React + TypeScript):
- Files and folders in kebab-case (`history-item.tsx`, `use-audio-recorder.ts`, `history.helpers.ts`); components PascalCase, hooks `useCamelCase`, helpers camelCase.
- Feature-first: `src/features/<page>/<page>.tsx` entry, `<page>.helpers.ts`, `hooks/use-<hook>.ts`, `<sub-component>/<sub-component>.tsx`. Shared primitives in `src/components/`. No barrel files (`index.ts`).
- Function components only (no `React.FC`, no classes); logic in hooks or helpers.
- Styling: Tailwind and shadcn/ui only, icons from lucide-react, no other UI or CSS library, no component CSS files. Semantic HTML and ARIA labels on interactive elements.
- `interface` for object shapes and props (no `I` prefix), `type` for unions and derived types. No `any`; narrow `unknown` with guards.
- Explicit conditions: `if (items.length > 0)`, `if (value != null)`, never `if (items.length)`.
- No `console.*` in new code: `logError`/`logWarn` (`src/components/lib/log.ts`) reach the log file through tauri-plugin-log. Colors: prefer theme tokens (`highlight-*`, `destructive`, `success`, `warning`) over palette shades (docs/ARCHITECTURE.md "Theme").
- Tests: vitest (`pnpm test`, `vitest.config.ts`, node environment), `<name>.test.ts` next to the code for pure logic. Component tests `<name>.test.tsx` with `@testing-library/react`, `// @vitest-environment jsdom` on the first line; mock Tauri (`@tauri-apps/api/core`), `@/i18n` and backend hooks, assert what the user sees (text, roles, the classes a past bug was about). A component bug comes with one.

Backend (Rust):
- Rust API naming (snake_case, PascalCase types, UPPER_SNAKE_CASE constants).
- One feature = one directory: `mod.rs` only re-exports, entry file named after the directory (`audio/audio.rs`), helpers in `helpers.rs`, types in `types.rs`. `main.rs` minimal, setup in `lib.rs`.
- Logging (upstream rule): user data (transcripts, clipboard, dictionary, device names) only at `trace!`; `info!` for startup, servers and one line per dictation; never a secret, room id or phone link at any level. The test `utils/log_privacy_tests.rs` fails on a non-trace log formatting a text-named variable (`text`, `transcript`, `replacement`...): name variables after what they hold, silence a false positive with `// log privacy: not user text` above the macro.
- `policy.json` (docs/ARCHITECTURE.md "Administrator policy"): released keys and words never get renamed, removed or a new meaning; retire a key with a migration in `RETIRED`, rename a word with `#[serde(alias)]`, never narrow a value's validation. A new key or word goes in `KEYS` / `VALUES` (`admin/policy_keys.rs`) with the coming version, plus its fixture and the website's "Depuis" column (the tests say what is missing). `/api/health` and `get_admin_status` answers only gain fields.
- Commands never run on the main thread (`command_thread`, docs/ARCHITECTURE.md "Interface responsiveness"): one needing AppKit or GTK goes through `run_on_main_thread`; one that may take over ~300 ms (process, device, network, hashing, a lock a dictation holds) is `async` so it does not delay the others.
- Fallible functions return `Result<T, E>`; `panic!` only for bugs. Prefer `match` over `if let`/`else if` chains on enums.
- `cargo fmt` and `cargo clippy` clean before committing; few new dependencies.

Pre-push hook (`.githooks/pre-push`, about 15 s; enable once per clone with `git config core.hooksPath .githooks`, needs `cargo install cargo-audit`): `cargo audit` (src-tauri, PhoneMic_server), `pnpm audit --prod` (app, `website/`), `pnpm test`, `pnpm lint` (also lints JS files; gitignored and generated files go in its `ignores`) and the script tests (`python -m unittest discover -s scripts -p 'test_*.py'`, stdlib only: release notes, and Tauri npm plugins matching their crate's major.minor in `Cargo.lock`, which `tauri build` requires). An advisory that cannot be fixed yet goes in `src-tauri/.cargo/audit.toml` (or `pnpm.auditConfig.ignoreGhsas`) with why it does not reach Plumed and the date checked; remove it once fixed. Unmaintained, unsound and yanked warnings do not block.

Development setup: [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), `bash scripts/fetch-ultimed-model.sh` once (dev builds use it while no model is downloaded), `pnpm install`, `pnpm tauri dev`.

AI-assisted contributions: the contributor answers for every line (understand, challenge, test by hand); untested, unreviewed AI output gets closed.

## 8. Other

- Instruction files (AGENTS*.md, docs/ARCHITECTURE.md, TODO.local.md) are loaded into every session, so keep them terse: rewrite the paragraph rather than append, and keep no history (dates, hashes, run ids, benchmarks, "released in"), which belongs in git log and changelogs.
- Backlog: `TODO.local.md` (gitignored, imported through `AGENTS.local.md`) is the single backlog, no ad-hoc note files. It goes stale fast, so:
  - Planning: when asked what to do next, or before a multi-step task, plan from its "Next" section and say which items the work covers.
  - Trust but verify: check an item against the code and `git log` before working on it or reporting it as open.
  - Upkeep, in the same session as the work: delete an item once done (no ticking); for open items keep only the remaining action plus minimal context. Add every request the author queues or defers with the date asked and the author's decisions (one-line reason each), and record a decision that changes or cancels an item. Open follow-ups at session end (TODO left in code, device test, release step for the author) go there too.
- Docs stay in sync with code, in the same commit. Above all the PhoneMic protocol (`PhoneMic_server/protocol_details.md`, `PhoneMic_server/README.md`, `PhoneMic_server/protocol/`): any change to the wire format, handshake, crypto or relay routes updates them.
- Language: user-facing documentation (README, user docs, in-app text, PhoneMic server docs) in French; code, comments and developer or agent markdown (AGENTS*.md, docs/, changelog) in English.
- Machine-specific notes (testable OSes): `AGENTS.local.md` (gitignored), read it if present.
- Architecture and feature notes: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), included below.

---

I opted to put in the default Claude Code context the readme and architecture file so you never get them out of sync. Read PRIVACY_POLICY.md before touching network, telemetry, storage or logging code, and keep it in sync in the same commit.

@AGENTS.local.md

@docs/ARCHITECTURE.md

@README.md
