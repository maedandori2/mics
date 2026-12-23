# MICS Rust Native (Windows candidate)

Native MICS Settings + Core, derived from the latest upstream MICS-only
0.2.94 snapshot. This repository is an independent candidate. It does not
modify or deploy the existing MICS-only production installation.

## Portable package

- mics-settings.exe: Win32 Japanese Settings application.
- mics-core.exe: background production/DB/cloud agent plus local web server.
- www/: original local web and PWA resources.
- mics.ini.example: sanitized placeholder configuration; copy to mics.ini
  only in a separate test installation.

Target architectures are Win7 SP1 x86 and x64 using dedicated Rust Win7
targets, with Windows 10/11 runtime validation also required. No Launcher,
Core A/B, Tauri, WebView2, Rust installation on the target or automatic update.

Use Settings to save, start, stop and restart. Credentials retain the prior
DPAPI format and are decrypted only by the authorized Windows user/profile.
Do not copy actual settings or credential files to this public repository.

Local web remains available at http://127.0.0.1:8787. Use an appropriate PWA-
capable browser installed on that machine. Production lease, Firebird reads,
Turso/Cloudflare synchronization and TLS certificate checks remain in Core.

This is not yet a validated Windows 7 release. Windows runner CI, PE imports,
physical Windows SP1 x86/x64, Win10/11 UI, resource/soak/recovery testing and
data parity must pass before company deployment. See docs/native-win7.md for
feature parity, build instructions, limitations and rollback.
