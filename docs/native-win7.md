# Native MICS compatibility notes

Source snapshot: upstream maedandori/mics-only f7a31e98422cae128a9d5d46114d823bd8464f77 (0.2.94).
The native distribution is **two executables only**: mics-settings.exe and
mics-core.exe. It includes local web/PWA assets (www), a sanitized INI example
and guidance. No launcher, Core A/B, Tauri, WebView2, signing service or
automatic update. A candidate is not a production release.

## Build requirements

The default runner mode remains the registered and approved non-signing
self-hosted Windows runner HONSYA172. Do not connect an untrusted public-
repository PR to the company runner. Verify is manual, restricted to the
repository owner and trusted development branch. On 2026-12-23 the owner
explicitly approved GitHub-hosted Windows Verify for this repository only.
Select runner_mode=hosted to run on the disposable windows-2025 x64 image.
It provisions Node 22 and the pinned Rust nightly-2026-12-22 with rust-src;
self-hosted mode does not install toolchains and requires preprovisioned
Visual Studio C++ Build Tools + Windows SDK x86/x64, Node 22 and pinned
Rust/rust-src under the runner's own account. Both modes verify actual C++
tools and SDK libraries. There is no automatic fallback. Hosted Windows
Verify is a modern Windows VM, not an actual Windows 7 SP1 runtime test. No Rust or Node installation is
required on the target. Rust documents i686-win7-windows-msvc and
x86_64-win7-windows-msvc as Tier 3:
https://doc.rust-lang.org/rustc/platform-support/win7-windows-msvc.html
Rustup does not ship Win7-target std; use cargo -Z build-std from matching
source. The workflow uses static CRT flags and checks architecture, PE
subsystem version and known incompatible imports. This denylist is not a
full Win7 DLL-export compatibility proof. Real clean Windows 7 SP1 x86 and
x64 are separate acceptance checks, including current certificate roots/
patches and TLS/WSS connectivity. Existing rustls peer certificate validation
remains on; root trust failure must fail safely, never be bypassed. Browser
PWA compatibility depends on the actual installed browser (Windows 7 system
Internet Explorer is not a PWA browser).

## Native feature coverage

- Japanese general/connection/credentials/sync controls, startup preference
  (HKCU Run), separate save/save+restart, direct start/stop/restart.
- Local running status and version, local web opening, connection test and
  registration through Core, alias/status-color synchronization through the
  existing local endpoint.
- DPAPI vault uses the same Windows user path and encryption/JSON format.
  Empty secret fields reuse previously stored values; unknown INI keys,
  comments and other sections remain intact. A different Windows user/machine
  cannot assume it can decrypt a copied DPAPI file.
- Existing read-only SQL/first-ten export maintained in Core. Native settings
  does not implement its own SQL execution and does not relax guards.
- Hour/day/operation traffic, 1/7/30-day view, Firebird connection/SQL/
  transaction/cache diagnostics and UTF-8 BOM CSV using existing counters.
- Existing local web/PWA assets, local-only server, Firebird production/plan
  sampling, cloud/lease/realtime protocol, Turso/Cloudflare transport retained.
- Direct Core startup keeps installation lock. Stop writes a request tied to
  PID and creation time, checks full executable path, waits for existing drain
  boundaries; no image-wide taskkill and no forced restart if drain times out.
  Start refuses an occupied local service or running lock.
- Old updater-specific controls (Launcher/Core A/B, independent Web update,
  old signed-release unblock/certificate installation) intentionally not
  copied into the unsigned distribution. Do not unblock unsigned/unverified
  code or install trust certificates automatically. Current installed local
  Web assets may continue to be selected; no automatic fetch or update command
  execution. A read-only download verification/unblock workflow requires an
  actual signed/hash-published native release and separate review.

## Candidate and release gates

CI host tests and isolated native Settings CLI smoke verify synthetic disabled
config, DPAPI roundtrip with temporary LOCALAPPDATA, one Core, graceful
restart, local web/PWA assets and stop. CI-only loopback port 48787;
production unchanged at 8787. Candidate packages must be built without the
CI feature. The smoke test does not exercise a physical Firebird or a real
Windows 7 desktop. Perform clean Win7 SP1 x86/x64, Win10/11 GUI, Japanese
scale/font, startup preference, real-world old INI/DPAPI test under an
authorized test profile, long-running connection/recovery/transaction soak
and resource comparisons before release. Do not run against a company
production database or publish a release yet.

## Configuration and rollback

Back up the existing installation folder and DPAPI vault under the same
Windows account. Stop the original Agent using its existing Settings before
starting the native copy in a separate test folder. Do not have the original
Launcher and native Core competing for the same port/lease. Keep original
binaries and config unmodified. To roll back, stop native Core from native
Settings and restore the old startup path and original installation, under
the same Windows user. No database schema or trigger changes are required.

## Feature parity matrix (source and test evidence; not a deployment sign-off)

| Legacy feature | Native implementation | Current verification |
|---|---|---|
| General and connection fields, Japanese labels | Same 8 settings fields + standby checkbox | Rust INI tests; Japanese source contract; actual Win7 visual pending |
| DPAPI password, sync token, coordinator token and reveal | Same vault, blank preserves, password masking and reveal | Windows type-check only; actual DPAPI fixture smoke pending |
| Windows login startup | Same HKCU key; native EXE path, refuses unrelated installation | Windows type-check only; actual registry behavior pending |
| Save / save-and-restart and dirty indicator | Native controls, background save, direct verified restart | Linux INI contract; actual Win7 UI and process smoke pending |
| Core start/stop/restart, status, version/interval | Installation lock; verified PID, creation time, executable path; existing graceful drain | Windows type-check; process smoke and physical machine pending |
| Connection / registration, local web and alias/status colors | Original Core CLI + local endpoint | Source reuse; isolated actual Win7 tests pending |
| SQL inspection, first ten export | Original read-only Core CLI, Japanese errors | Inherited Rust tests, native UI source contract; actual Windows fixture pending |
| Communication statistics and CSV | Native text display, 1/7/30 day, original counters | Synthetic Rust formatting/CSV tests; visual parity pending |
| Local web/PWA and machine/schedule/alias features | Same original web archive and build scripts; no WebView2 | Local production asset build and JS tests; physical old browser offline tests pending |
| Lease/Firebird/schedule/Turso/Cloudflare realtime | Original Core logic + coordinated connection optimization | Unit tests / disposable DB benchmark separate report; factory not tested |
| Launcher watchdog and A/B update/rollback | Intentionally absent per request; direct standalone lifecycle | Source/CI contract; manual old-installation rollback procedure |
| Automatic/admin update downloads, component-update UI | Disabled/removed (no executable download or update command handling) | Source contract; isolated core web-version smoke pending |
| Former signed release unblock / certificate details | Not ported into unsigned candidate; no security bypass | Requires verified signed/hash release decision if needed later |

Native UI retains Japanese functionality but is not a pixel-for-pixel Tauri copy.
The old page-based layout is grouped into a native main window, a SQL window,
and a communication-statistics window. Long filenames, machine names and
Windows 7 display scaling require real visual QA. No Win7 compatibility claim
until successful x86/x64 linking, import audit and actual SP1 runtime tests.

## Integrated candidate verification (23 Dec 2026)

- Integrated native + Firebird persistence + HTTP pool from f7a31e9. Linux pinned nightly-2026-12-22 `cargo test --offline --locked --bins`: Core 66 passed, 1 ignored (disposable Firebird fixture); Settings 9 passed, 0 ignored, no failed tests. Host tests cannot prove a Windows build. `npm ci`, local production web build, and 44 JS tests passed (test command run at repository root). Initial JS command from local-vue failed solely because existing tests expect the repo root; corrected working directory without modifying tests.
- Real local loopback test counted 6 TCP accepts with 6 fresh HTTP agents vs 1 accept with the shared agent for the same 6 requests; no request-count reduction claimed. Connection: close and lost-response POST behavior tested without immediate duplicate replay. Production HTTPS/TLS, actual Firebird server, CPU, RAM, SQL count and TCP counts on factory hardware remain unmeasured.
- Win7 i686 and x86_64 std/UI-only type checking passed on the separate local harness. Full core TLS-enabled linking and actual PE import audit need the Windows runner. The harness is not included in this repository and is not a candidate distribution.
- Admin software-update status in Machine-Control may still show the legacy Launcher migration hint; no fake ACK, backend update, or new release publishing is performed. Standalone native readiness and agent data protocol are preserved; admin UI parity must be checked in a controlled trial.
- Manual workflow is restricted to the owner and the named development branch; the default-branch workflow registration itself has no push/PR trigger, no release step and cannot run the default branch. Runner HONSYA172 must be registered and provisioned first.
- Disposable Firebird 3.0.12 extraction test did not run: server configuration isolation could not guarantee a loopback-only listener; stopped it before database benchmark, verified no remaining listener. The real fixture stays ignored and factory metrics unmeasured. Do not remove this safety gate.

## Verify and direct prerelease publication (2026-12-23)

The owner approved direct prerelease publication only after successful
Windows Verify and merge into main. Verify builds and inspects x86/x64 ZIPs,
logs byte counts and SHA256, and no longer uploads Actions artifacts. A
separate owner-only manual release workflow on the exact merged main SHA
proves the successful hosted Verify run and its exact PR #1 head, the normal
merge parent and identical tree. It rebuilds locked sources, reruns all
verification/PE checks on the modern hosted Windows VM and publishes the
native-v0.2.94 prerelease directly with two ZIP files and SHA256SUMS.txt.
No existing tag or release is overwritten. A failed publish after atomic
tag creation requires explicit inspection; no automatic retry/overwriting.
The build script can run in release mode only via the official hosted
main workflow with the exact approved SHA. Verify has read-only repository
permissions; the release job's publishing step alone exposes its scoped
write token to gh.

Known CI failure 51333659475: Windows PowerShell 5.1 stripped nested quotes
from the Node version JavaScript expression, yielding
process.versions.node.split(.)[0]. Replaced it with parsing node --version
using a quote-safe Node 22 version regex. Toolchain and x86/x64 SDK preflight
had already passed in that run. Hosted validation is not physical Win7 SP1.
Do not deploy to the factory or replace the stable agent on this evidence.

Known CI failure 51335379474: host HTTP pool fixture counted 6 pooled TCP
accepts instead of 1, despite 67/68 Core tests passing. Winsock accept inherits
nonblocking mode from the listener; the fixture treated WouldBlock as a closed
connection and dropped the peer. Set accepted fixture sockets to blocking mode
with bounded deadlines; fail explicitly on read errors rather than hiding fixture
failures. Production HTTP pool, TLS, request count and strict 1-TCP/6-request
assertion remain unchanged. The subsequent Windows Verify must confirm the fix.
Reference: https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-accept
