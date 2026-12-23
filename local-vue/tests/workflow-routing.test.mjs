import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const root=new URL('../../',import.meta.url);
const source=p=>readFileSync(new URL(p,root),'utf8').replace(/\r\n/g,'\n');
const workflow=source('.github/workflows/verify-native.yml');
const script=source('scripts/verify-native.ps1');
test('public repository cannot trigger a company runner from push, PR or fork',()=>{
 assert.match(workflow,/^on:\n  workflow_dispatch:$/m);
 assert.doesNotMatch(workflow,/^  (?:push|pull_request|pull_request_target|workflow_run):/m);
 assert.match(workflow,/github\.repository == 'maedandori2\/mics'/);
 assert.match(workflow,/github\.actor == 'maedandori2'/);
 assert.match(workflow,/github\.triggering_actor == 'maedandori2'/);
 assert.doesNotMatch(workflow,/github\.ref == 'refs\/heads\/main'/);
 assert.match(workflow,/github\.ref == 'refs\/heads\/feat\/native-win7-persistent'/);
 assert.match(workflow,/default: self-hosted/);
 assert.match(workflow,/type: choice/);
 assert.match(workflow,/options:\n\s+- self-hosted\n\s+- hosted/);
 assert.match(workflow,/fromJSON\(inputs\.runner_mode == 'hosted' && '"windows-2025"' \|\| '\["self-hosted","Windows","X64","HONSYA172"\]'/);
 assert.match(workflow,/RUNNER_ENVIRONMENT -ne 'github-hosted'/);
 assert.match(workflow,/RUNNER_ENVIRONMENT -ne 'self-hosted'/);
 assert.match(workflow,/RUNNER_NAME -ine 'HONSYA172'/);
 assert.match(workflow,/Unknown runner mode/);
 assert.match(workflow,/if: inputs\.runner_mode == 'hosted'\n\s+uses: actions\/setup-node@[0-9a-f]{40}/);
 assert.match(workflow,/package-manager-cache: false/);
 assert.match(workflow,/-RunnerMode \$env:MICS_RUNNER_MODE/);
 assert.ok(workflow.indexOf('RUNNER_NAME')<workflow.indexOf('actions/checkout'));
 assert.match(workflow,/persist-credentials: false/);
 assert.doesNotMatch(workflow,/windows-latest|contents: write|action-gh-release|secrets\./);
});
test('candidate packaging is native, dual-architecture and no release',()=>{
 const cargo=source('Cargo.toml');
 assert.deepEqual([...cargo.matchAll(/\[\[bin\]\]\nname = "([^"]+)"/g)].map(m=>m[1]),['mics-settings','mics-core']);
 assert.doesNotMatch(cargo,/tauri|webview2/i);
 assert.match(script,/MICS-native-win7-x86\.zip/);
 assert.match(script,/MICS-native-win7-x64\.zip/);
 assert.doesNotMatch(workflow,/upload-artifact/);
 assert.match(script,/SHA256SUMS\.txt/);
 assert.match(script,/i686-win7-windows-msvc/);
 assert.match(script,/x86_64-win7-windows-msvc/);
 assert.match(script,/-Z build-std=std,panic_abort --locked --release/);
 assert.match(script,/target-feature=\+crt-static/);
 assert.match(script,/Package must contain exactly two EXEs/);
 assert.match(script,/\$dumpbin \/imports/);
});
test('runtime verification isolated from production credentials and ports',()=>{
 assert.match(script,/native-ci-loopback/);
 assert.match(script,/coordinator_url=\n/);
 assert.match(script,/enabled=0/);
 assert.match(script,/LOCALAPPDATA=Join-Path \$fixture 'localappdata'/);
 assert.match(script,/MICS_NATIVE_TEST='isolated'/);
 assert.match(script,/--native-self-test/);
 assert.match(script,/LOCALAPPDATA=\$originalAppData/);
});

test('remote update and legacy supervisor are absent from runnable core',()=>{
 const core=source('src/main.rs'),web=source('src/web_update.rs');
 assert.doesNotMatch(core,/MICS_SUPERVISED|MICS_TRIAL_|remote_update_request/);
 assert.doesNotMatch(web,/pub fn start\(|pub fn queue_remote\(|fn download\(/);
 assert.match(web,/"web_update_supported":false/);
 assert.match(core,/native_lifecycle::CoreRun::acquire/);
 assert.match(core,/Unknown command/);
});

test('only the disposable hosted VM may install pinned build tools',()=>{
 assert.match(script,/param\(\[ValidateSet\("self-hosted","hosted"\)\]/);
 assert.match(script,/Hosted mode requires a GitHub-hosted VM/);
 assert.match(script,/Self-hosted mode requires HONSYA172/);
 assert.match(script,/Runner mode or architecture mismatch/);
 assert.match(script,/if\(\$RunnerMode -eq 'hosted'\)\{\n  rustup toolchain install \$toolchain --profile minimal --component rust-src/);
 assert.match(script,/nightly-2026-12-22/);
 assert.match(script,/Windows SDK x86\/x64 headers or static CRT libraries missing/);
 assert.match(script,/Node 22 required/);
 assert.doesNotMatch(script,/danger_accept_invalid_certs|--insecure/i);
});

test('Windows PowerShell version check avoids quote-stripped node -p expression',()=>{
 assert.match(script,/\$nodeVersion=\(node --version\)\.Trim/);
 assert.doesNotMatch(script,/\$nodeMajor=node -p/);
});
test('release build must be hosted on official main workflow at exact SHA',()=>{
 assert.match(script,/\[switch\]\$ReleaseMode/);
 assert.match(script,/if\(\$ReleaseMode\)/);
 assert.match(script,/release-native\.yml@refs\/heads\/main/);
 assert.match(script,/\$env:GITHUB_SHA -cne \$env:MICS_RELEASE_SHA/);
 assert.match(script,/\$checkedOut -cne \$env:MICS_RELEASE_SHA/);
 assert.match(script,/Verify requires the trusted development branch/);
 assert.match(script,/SHA256SUMS\.txt/);
 assert.match(script,/git diff --exit-code HEAD/);
 assert.doesNotMatch(script,/GH_TOKEN|gh release create|upload-artifact/);
});

test('owner-only release proves normal exact verified merge before direct publication',()=>{
 const release=source('.github/workflows/release-native.yml');
 assert.match(release,/^on:\n  workflow_dispatch:$/m);
 assert.doesNotMatch(release,/^  (?:push|pull_request|pull_request_target|workflow_run):/m);
 assert.match(release,/github\.repository == 'maedandori2\/mics'/);
 assert.match(release,/github\.actor == 'maedandori2'/);
 assert.match(release,/github\.triggering_actor == 'maedandori2'/);
 assert.match(release,/github\.ref == 'refs\/heads\/main'/);
 assert.match(release,/github\.sha == inputs\.expected_sha/);
 assert.match(release,/run\.head_sha -cne \$env:VERIFIED_HEAD/);
 assert.match(release,/run\.conclusion -ne 'success'/);
 assert.match(release,/\.github\/workflows\/verify-native\.yml/);
 assert.match(release,/labels -contains 'windows-2025'/);
 assert.match(release,/merged\.parents\.sha/);
 assert.match(release,/merged\.tree\.sha -cne \$head\.tree\.sha/);
 assert.match(release,/needs: gate/);
 assert.match(release,/persist-credentials: false/);
 assert.match(release,/verify-native\.ps1 -RunnerMode hosted -ReleaseMode/);
 assert.match(release,/Release tag already exists/);
 assert.match(release,/Release already exists/);
 assert.match(release,/gh api --method POST/);
 assert.match(release,/gh release create \$tag .* --verify-tag --prerelease --latest=false/);
 assert.match(release,/SHA256SUMS\.txt/);
 assert.doesNotMatch(release,/upload-artifact|download-artifact|windows-latest|secrets\./);
});
