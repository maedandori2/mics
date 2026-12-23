# MICS Native development

This repository is an experimental two-executable Rust agent. Work on an isolated branch. Do not modify the source MICS-only repository or any factory installation, Firebird data/schema/trigger, Cloudflare resource, or production database. Never commit secrets, DPAPI vaults, real INI files, logs, or production data.

Use pinned Rust/Node dependencies and the trusted manual HONSYA172 Windows verification workflow only. Do not run untrusted PR/fork code on a company runner. Do not enable auto-update, Tauri, WebView2, launcher, Core A/B, signing, or release publishing. Before a final release, verify both the native Win32 and database optimization requirements, x86/x64 PE imports, actual Windows 7 SP1 runtime and controlled rollback. No production rollout without owner approval.

Use mock or disposable loopback Firebird/HTTP/WS fixtures only. Preserve TLS verification, read-only database transactions, valid lease fencing, existing realtime/SQL cadence and local PWA behavior. Report measured and synthetic results separately.
