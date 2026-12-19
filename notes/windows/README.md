# Windows fixes — notes, review findings, upstream status

Companion notes for branch `fix/windows-audio-capture` (3 commits on top of upstream `2166bc6`):

- `e0cfd73` fix(windows): stage bundled runtime files next to the dev executable
- `51b106a` fix(audio): recover Windows capture on device changes and coalesce ASR speech
- `46b6bbc` fix: default transcript language preference to auto

This branch only holds notes and the local build recipe. It is **not** part of a pull request.

## Code review (security + performance) — findings fixed in the branch

| # | Severity | Issue | Fix |
|---|---|---|---|
| 1 | Bug (logic) | `set_system_stream_after_swap` notifies the monitor with `("", Some(new_output))`; on non-Linux `notify_mic_swapped` replaced the mailbox, so the monitor tracked a microphone named `""` → `Device disconnected: '' (Microphone)` | `device_monitor.rs`: merge semantics on every platform (empty mic name = unchanged, `None` = system unchanged); skip empty mic in update loop |
| 2 | Perf | Windows maintenance polled WASAPI (`host_from_id`, default device/config, or full device enumeration for pinned roles) every 2 s | `recording_commands.rs`: `WIN_MAINT_TICK` throttles polling to every 3rd tick (~6 s); a broken stream bypasses the throttle (`is_broken`) for immediate rebuild |
| 3 | Perf | `build.rs` / `build/onnxruntime.rs` re-copied ~110 MB (ffmpeg + ONNX DLLs) on every build-script run | `stage_file()` copies only when size differs or target is older than source |
| 4 | Cross-platform warning | `let is_microphone` in `stream.rs` declared unconditionally, used only on Windows | declared only under `#[cfg(target_os = "windows")]` |
| 5 | Robustness | `handle_stream_error` warned on every error callback even when the stream was already broken | warn only when the role transitions to broken |
| 6 | Cleanup | `windows_audio::reset()` was dead code | called at recording start (before streams open) to clear stale endpoint state; `#[allow(dead_code)]` removed |

Validation on the dev box: `cargo check -p meetily` → 0 errors; `cargo test -p meetily --lib speech_coalescer` → 5 passed.

## Upstream tracker status (checked 2026-12-17, Zackriya-Solutions/meetily)

Acknowledged:

- **#851** OPEN "Mic and system tracks drift apart in the mixing ring buffer" + **PR #852** OPEN (+154/-50, touches `audio/pipeline.rs`) — acknowledged Mix behavior and a pending fix. Rebase coordination needed if it merges first.
- **#918** OPEN CI pinned to Rust 1.99.1: `ort-sys 2.0.0-rc.10` panics on new cargo build-dir layout (Windows), `tauri-build 2.6.1` on Linux; local Rust 1.100 builds affected.
- **#942** OPEN unsigned/debug builds need updater signing key (`createUpdaterArtifacts: true`); workaround used here: overlay config sets `createUpdaterArtifacts: false`.
- **#843** OPEN Windows builds embed CRLF migration checksums (DB rejected across LF/CRLF builds).
- **#685** Missing Vulkan Runtime on clean Win11; **#410** offline install; **#633** build from source on Windows.
- **#962** CLOSED/NOT_PLANNED 2026-12-17 "Windows recording startup issue".
- Audio symptoms: **#220** echo/choppy audio (Windows laptop mic+speakers), **#578** VAD 0% speech despite full `audio.mp4` (Windows), **#594** crash `0xc0000409` while recording speech (Windows), **#135** Win11 record+transcribe fails; **#241/#642/#823/#970** multitrack / attribution / fake level meter.
- Linux-only analogs: **#701, #896, #383, #273** system audio missing; **#433** PipeWire glitch.

Not acknowledged anywhere (no issue, no PR):

- `pnpm tauri dev` does not stage bundled runtime resources (`onnxruntime.dll`, `onnxruntime_providers_shared.dll`, `ffmpeg.exe`, `templates/`) next to `target\debug\meetily.exe` → "Speech recognition could not initialize" / recordings not saved. `docs/BUILDING.md` Windows section has no note.
- Windows capture recovery: following default mic/loopback endpoint changes, rebuilding on mix-format change, marking broken WASAPI streams for rebuild instead of burning the auto-stop budget.
- `LANGUAGE_PREFERENCE` defaulting to `auto-translate` (old closed #41, open #581 mention language but not this default).

## Build recipe used on this machine (2026-12-17)

`build-release.ps1` (copied next to this file) does everything from PowerShell: sets the MSVC/SDK/Ninja/LLVM-18 environment, builds `llama-helper` (release), runs `pnpm exec tauri build --bundles nsis --config tauri-release.local.json` (bump `version` above upstream so the updater does not offer the official build; `createUpdaterArtifacts: false` for unsigned builds), and copies `meetily_<ver>_x64-setup.exe` to `%USERPROFILE%\Downloads`.

Requirements: LLVM 18 libclang (`C:\Users\waldo\AppData\Local\Programs\llvm-18.1.8\bin`) because bindgen 0.69.5 mis-parses `whisper.h` under LLVM 22 and the bundled Linux bindings fail MSVC layout assertions; `CMAKE_GENERATOR=Ninja`; `CMAKE_PROJECT_INCLUDE=<repo>/.github/force-portable-ggml.cmake`; `RUSTFLAGS=-C target-cpu=x86-64-v2`; `CMAKE_DISABLE_FIND_PACKAGE_OpenSSL=TRUE`.

Do not run `pnpm tauri:dev` and `pnpm tauri:build` at the same time — both use `frontend/.next`; the release `pnpm build` clobbers the dev server's assets and the dev window renders unstyled HTML. A standalone `target\debug\meetily.exe` shows the same blank page (needs the dev server on :3118).

Installer built 2026-12-17 01:28: `meetily_0.5.1_x64-setup.exe`, 42,242,026 bytes, SHA-256 `b07ea01a91676a32b103a0478cb31a1aaac6427f6ceff5c7094248c2f8bdcf59`.

## Git layout

- `origin` = https://github.com/waldohampton/meetily (fork), `upstream` = https://github.com/Zackriya-Solutions/meetily
- Branches: `fix/windows-audio-capture` (work), `notes/windows-fixes` (this), `backup/pre-review` (pre-review commit set `3d79e26`).
- PR compare link (not opened): https://github.com/Zackriya-Solutions/meetily/compare/main...waldohampton:meetily:fix/windows-audio-capture
