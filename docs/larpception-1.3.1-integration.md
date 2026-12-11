# LarpCeption + LARP 1.3.1 integration

## Exact sources

- LarpCeption: `7c8c211bbf4c1c01c075bc22a9d800dc6d8e8f16` (original `main`).
- LARP: `v1.3.1-rc.4`, `68ab8ca4225e43c7211ad1c96bd2a43694b760ef`.
- Release: <https://github.com/larpcity/larp/releases/tag/v1.3.1-rc.4>.
- Integration branch: `codex/larp-1.3.1-integration`.
- Shared content base: `v1.2.3`. LarpCeption imported upstream as snapshots,
  so ordinary ancestry does not describe its upstream base. The three-way
  merge used this content base, followed by manual resolutions and testing.
  This source snapshot preserves the source revisions above; local commit
  history is excluded from the published repository.

As checked on 2026-12-11, the published Windows NVIDIA 1.3.1 release is
**rc.4**. The new server's bare `v1.3.1` tag points to an older imported AMD
RDNA2 branch; it was not used as the mainline release. This is a custom
integration, not an official stable 1.3.1 build.

## Integration choices

| Area | Combined behavior |
|---|---|
| Upstream features | Bring forward rc.4 settings, input, diagnostics, shader fixes, pipeline manifests and runtime fixes. |
| Pipeline compilation | Keep LarpCeption FIFO scheduling, worker policy and cull-first handling; retain upstream duplicate-stage avoidance, worker ownership and manifest logic. |
| Heap/view tracking | Keep the compact watch index, incremental spans and copy-on-write held snapshots. Use upstream monotonic frame admission; release the tracking mutex before refreshing GPU resources. |
| Uploads | Keep deferred copies outside the feed mutex and in-place uploads. Preserve upstream coalescing's staging-piece counts, releasing every allocation exactly once. |
| GPU allocation | Keep cached texture requirements, heap creation serialization, memory budget callbacks, residency and readback optimizations. Preserve adapter/driver/PIX PSO cache scoping. |
| Shader optimization | Keep extra load, wave, loop, barrier and culling passes. Combine upstream CFG simplification, float-phi repair, DCE and allocation-free value numbering. Handle newly generated calls and retire dead references before reusing function IDs. |
| Shader caching | Preserve scoped cache rules. Register additional core modules without duplicating scoped/test sources. Cache impact: **FULL**. |
| Frame generation | Use upstream camera/history validation and NGX-to-FSR fallback; keep LarpCeption frame-pacer priority changes. The older camera implementation is superseded. |
| Mouse | Keep the dedicated Raw Input thread and upstream HWND capture ownership/retargeting fixes. Both input paths share delta handling. |
| Audio | Port AVX2/FMA kernels to upstream's 1024-point complex FFT / real-transform convolution. Keep NaN-block filtering, dry reverb bypass and scalar fallback. Retain asynchronous convolution and Opus conversion. |
| Async DSP completion | Wait for previous work even for null-input commands, preserving ticket order. Fall back to synchronous processing if the worker cannot start. Deactivation waits for pending work. |
| Tests | Keep both projects' applicable tests. Adapt assertions for the preserved FIFO policy, merged CFG shape and compact watch-index representation. |

No new runtime environment switches were introduced. Existing LarpCeption
switches, including `LARP_ASYNC_DSP=0`, remain available. The unconditional
upstream half-interpolation fix supersedes the older gated implementation;
its legacy switch no longer disables that upstream fix.

## Validation

Toolchain: Windows x86-64, Rust 1.98.1 MSVC, Visual Studio 2022 C++ 14.38,
Windows SDK/DXC 10.0.22621.

- `cargo test --workspace --locked --offline`: **1,627 passed, 0 failed,
  58 ignored**. Ignored tests are opt-in benchmarks/hardware tests.
- `cargo check --workspace --features diagnostics --locked --offline`: passed.
- `cargo test --workspace --features diagnostics --locked --offline --no-fail-fast`:
  **1,632 passed, 0 failed, 59 ignored**. This run disabled incremental caches
  and test debug symbols. Runtime diagnostic
  paths, including GPU/view tracking, were exercised separately from release.
- The required `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
  regression passed in the workspace tests.
- FFT round-trip, convolution/reference comparison, NaN recovery, SIMD ring
  wraparound and asynchronous ticket sequencing passed.
- Optimizer determinism/idempotency, wave32/wave64 translation cases,
  scoped cache rules and source completeness passed.
- All 11 locale JSON files parse; `git diff --check` passed.
- No `linux/` directory exists in this snapshot; its shell checks are not applicable.
- The optional Node PR-guardrail harness requires Ruby, which is not installed;
  that CI tooling check could not run on this host.

Automated GPU tests can skip unsupported device/backend paths. These results
do not establish full AMD/wave64 hardware coverage. In-game visuals, FPS, frame-time tails, long-session stability,
Linux/Wine and AMD runtime behavior have **not** been verified. Retaining
performance changes does not guarantee an FPS increase in every scene.

## Build

With Rust, MSVC and DXC installed:

```powershell
$env:LARP_BUILD = 'v1.3.1-rc.4-larpception-local'
cargo test --workspace --locked
cargo check --workspace --features diagnostics --locked
cargo build --release -p larp --locked
```

Deploy `target/release/larp.exe` with `target/shader-replace/`, compiled by the
build script. Release uses thin LTO. The optional LarpCeption `dist` profile
still provides fat LTO; it is not the default package for this task.

## 使用本地更新包

1. 关闭 LARP，备份原有 `bin/larp.exe` 和整个 `bin/shader-replace/`。
2. 以官方 **v1.3.1-rc.4 Windows NVIDIA FULL** 的完整运行目录为基础，将本地更新包
   的 `bin` 合并到它的 `bin`。更新包不能替代 FULL 包中的 D3D12、DLSS、FSR 等运行库；
   不要只复制 exe 而遗漏配套着色器。
3. 沿用启动脚本、设置和存档启动。着色器规则已变化，首次启动会按新的缓存键重新
   编译相关缓存，可能耗时较长。不要删除存档或整个数据目录。

回退时，关闭程序后恢复备份的 exe 和着色器目录。此仓库只包含源码，不包含个人配置、
存档、日志、游戏文件或编译好的运行库。
