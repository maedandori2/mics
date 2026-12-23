import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const settings=readFileSync('src/bin/mics-settings.rs','utf8');
const ops=readFileSync('src/native_settings_ops.rs','utf8');
const version=JSON.parse(readFileSync('local-vue/package.json','utf8')).version;
test('native Core, Settings and local Web use the shared package version',()=>{
 const match=readFileSync('Cargo.toml','utf8').match(/^version\s*=\s*"([^"]+)"/m);
 assert.equal(match?.[1],version);
 assert.match(settings,/env!\("CARGO_PKG_VERSION"\)/);
 assert.match(ops,/env!\("CARGO_PKG_VERSION"\)/);
});
const tabs=readFileSync('www/vue-v'+version+'/js/local-horizontal-tabs.js','utf8');
test('Japanese native settings retain configuration, agent actions, SQL and traffic',()=>{
 for(const label of ['一般設定','接続設定','認証情報','同期設定','予備機を有効にする','データベース調査','端末名','接続テスト・端末登録','別名・状態色を同期','設定を保存','保存して再起動','Windows 起動時に自動起動','全テーブルの先頭10件を保存','通信統計','CSVを保存','起動','停止','再起動','ローカル画面を開く','自動更新：無効'])assert.ok(settings.includes(label),label);
 for(const old of ['Chạy SQL','Tên máy','Lưu 10 dòng','Enable standby agent /','Open Local Web','Start Agent /','updater::install_with_progress','tauri::','WebView2'])assert.ok(!settings.includes(old),old);
 assert.ok(ops.includes('credentials::save'));
 assert.ok(ops.includes('merge_ini(&raw,f)'));
});
test('local header uses current polling mode and interval',()=>{
 assert.ok(tabs.includes("mode==='STANDBY'"));
 assert.ok(tabs.includes('poll_interval_seconds'));
 assert.ok(!tabs.includes('約5分間隔'));
});
test('native settings delegates process identity checks and preserves readonly SQL',()=>{
 const life=readFileSync('src/native_lifecycle.rs','utf8');
 assert.match(life,/GetProcessTimes/);
 assert.match(life,/QueryFullProcessImageNameW/);
 assert.match(life,/core-process\.lock/);
 assert.match(life,/DRAIN_RECEIPT/);
 assert.doesNotMatch(life,/Command::new\("taskkill"\)/);
 assert.match(ops,/--sql-query/);
 assert.match(ops,/--dump-tables/);
});
