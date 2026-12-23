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
 assert.match(workflow,/runs-on: \[self-hosted, Windows, X64, HONSYA172\]/);
 assert.ok(workflow.indexOf('RUNNER_NAME')<workflow.indexOf('actions/checkout'));
 assert.match(workflow,/persist-credentials: false/);
 assert.doesNotMatch(workflow,/windows-latest|contents: write|action-gh-release|secrets\./);
});
test('candidate packaging is native, dual-architecture and no release',()=>{
 const cargo=source('Cargo.toml');
 assert.deepEqual([...cargo.matchAll(/\[\[bin\]\]\nname = "([^"]+)"/g)].map(m=>m[1]),['mics-settings','mics-core']);
 assert.doesNotMatch(cargo,/tauri|webview2/i);
 assert.match(workflow,/MICS-native-win7-x86-verify-candidate/);
 assert.match(workflow,/MICS-native-win7-x64-verify-candidate/);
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
