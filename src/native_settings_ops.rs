//! Native settings operations. No updater or powershell bridge.
use crate::{credentials,native_form::{Form,read_ini,merge_ini,validate},native_lifecycle};
use std::{fs,path::Path,process::{Command,Stdio},os::windows::process::CommandExt,time::Duration};
use serde_json::{json,Value};
use winreg::{RegKey,enums::HKEY_CURRENT_USER};
const RUN_KEY:&str=r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME:&str="MICS-Only-Agent";
const NO_WINDOW:u32=0x08000000;
fn expected(dir:&Path)->String{format!("\"{}\"",dir.join("mics-core.exe").display())}
fn owned(dir:&Path,value:&str)->bool{
    value.eq_ignore_ascii_case(&expected(dir))||
        value.eq_ignore_ascii_case(&format!("\"{}\"",dir.join("mics-only.exe").display()))
}
pub(crate) fn startup_enabled(dir:&Path)->bool{
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).ok()
        .and_then(|k|k.get_value::<String,_>(RUN_NAME).ok()).is_some_and(|v|owned(dir,&v))
}
fn set_startup(dir:&Path,enabled:bool)->Result<(),String>{
    let k=RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)
        .map_err(|_|"設定は保存されましたが、自動起動の登録を開けません。")?.0;
    let current=k.get_value::<String,_>(RUN_NAME).ok();
    if enabled{
        if current.as_deref().is_some_and(|v|!owned(dir,v)){
            return Err("別のフォルダーの MICS が自動起動に登録されています。上書きしません。".into())
        }
        k.set_value(RUN_NAME,&expected(dir)).map_err(|_|"設定は保存されましたが、自動起動の登録に失敗しました。")?
    }else if current.as_deref().is_some_and(|v|owned(dir,v)){
        k.delete_value(RUN_NAME).map_err(|_|"設定は保存されましたが、自動起動の解除に失敗しました。")?;
    }
    Ok(())
}
pub(crate) fn save(dir:&Path,f:&Form)->Result<(),String>{
 validate(f)?;
 if f.autostart && RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).ok().and_then(|k|k.get_value::<String,_>(RUN_NAME).ok()).is_some_and(|v|!owned(dir,&v)){return Err("別のフォルダーの MICS が自動起動に登録されています。上書きしません。".into())}
 let ini=dir.join("mics.ini");let raw=read_ini(dir)?;let previous=credentials::load().ok();
 let secrets=credentials::Credentials{
  db_password:if f.password.is_empty(){previous.as_ref().map(|c|c.db_password.clone()).unwrap_or_default()}else{f.password.clone()},
  mics_sync_token:if f.sync_token.is_empty(){previous.as_ref().map(|c|c.mics_sync_token.clone()).unwrap_or_default()}else{f.sync_token.clone()},
  coordinator_token:if f.coordinator_token.is_empty(){previous.as_ref().map(|c|c.coordinator_token.clone()).unwrap_or_default()}else{f.coordinator_token.clone()}};
 let changed=!f.password.is_empty()||!f.sync_token.is_empty()||!f.coordinator_token.is_empty();
 let complete=!secrets.db_password.trim().is_empty()&&!secrets.mics_sync_token.trim().is_empty()&&!secrets.coordinator_token.trim().is_empty();
 if (f.enabled||changed)&&!complete{return Err("パスワードと2種類の認証トークンを入力してください。".into())}
 let tmp=dir.join(format!("mics.{}.ini.tmp",std::process::id()));
 fs::write(&tmp,merge_ini(&raw,f)).map_err(|_|"設定ファイルを書き込めません。")?;
 if ini.exists()&&fs::copy(&ini,dir.join("mics.ini.bak")).is_err(){let _=fs::remove_file(&tmp);return Err("設定のバックアップを作成できません。".into())}
 if changed&&credentials::save(&secrets).is_err(){let _=fs::remove_file(&tmp);return Err("認証情報を暗号化して保存できません。".into())}
 if fs::rename(&tmp,&ini).is_err(){let _=fs::remove_file(&tmp);return Err("設定を保存できませんでした。".into())}
 set_startup(dir,f.autostart)
}

pub(crate) fn status()->Value{
    ureq::AgentBuilder::new().timeout(Duration::from_secs(3)).build()
        .get(&format!("{}/api/status",native_lifecycle::local_base())).call().ok().and_then(|r|r.into_json::<Value>().ok())
        .filter(|v|v["ok"]==true).unwrap_or_else(||json!({"ok":false,"mode":"OFFLINE"}))
}
pub(crate) fn status_label(root:&Path)->String{
    let s=status();
    if s["ok"]==true && native_lifecycle::current_pid(root).map(u64::from)!=s["pid"].as_u64(){
        return format!("設定 mo{} ｜ 別のローカルサービスが稼働中（Native Core 未確認）",env!("CARGO_PKG_VERSION"))
    }
    let label=match s["mode"].as_str(){Some("ACTIVE")=>"稼働中",Some("STANDBY")=>"待機中",Some("MIRROR_ONLY")=>"閲覧専用",Some("OFFLINE")=>"停止中・未接続",_=>"確認中"};
    format!("設定 mo{} ｜ Core {} ｜ {} ｜ 同期間隔 {} 秒",env!("CARGO_PKG_VERSION"),s["version"].as_str().unwrap_or("—"),label,s["poll_interval_seconds"].as_u64().map(|n|n.to_string()).unwrap_or_else(||"—".into()))
}
pub(crate) fn test_connection(root:&Path)->Result<String,String>{
    let out=Command::new(root.join("mics-core.exe")).arg("--test-connection").current_dir(root)
        .creation_flags(NO_WINDOW).stdin(Stdio::null()).output().map_err(|_|"接続テストを開始できません。")?;
    let t=String::from_utf8_lossy(&out.stdout);
    if !out.status.success(){return Err("接続テストに失敗しました。保存済みの設定とネットワークをご確認ください。".into())}
    let result=|key|if t.contains(key){"成功"}else{"未確認"};
    Ok(format!("データベース疎通：{}\r\n調整サーバー：{}\r\n端末登録：{}\r\n※ SQLの実行や稼働権限の取得は行いません。",result("FIREBIRD_TCP_OK"),result("COORDINATOR_HTTP_OK"),result("D1_PRESENCE_OK")))
}
pub(crate) fn sync_aliases()->Result<String,String>{
    let r=ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build()
        .put(&format!("{}/api/aliases/sync",native_lifecycle::local_base())).call().map_err(|_|"別名・状態色の同期に失敗しました。")?;
    let data:Value=r.into_json().map_err(|_|"別名・状態色の応答を読み取れません。")?;
    if data["ok"]!=true{return Err("同期に失敗しました。".into())}
    Ok(format!("同期完了｜{}",data["synced_at"].as_str().unwrap_or("完了")))
}
pub(crate) fn inspect_sql(root:&Path,query:Option<String>)->Result<String,String>{
    // SQL policy and readonly execution remain in Core, not duplicated here.
    let path=root.join(format!("sql-inspector-{}.sql",std::process::id()));
    let mut cmd=Command::new(root.join("mics-core.exe"));
    if let Some(query)=query {
        if query.len()>100_000{return Err("SQL 文が長すぎます。".into())}
        fs::write(&path,query).map_err(|_|"SQL 文を保存できません。")?;
        cmd.arg("--sql-query").arg(&path);
    }else{cmd.arg("--dump-tables");}
    let out=cmd.current_dir(root).creation_flags(NO_WINDOW).stdin(Stdio::null()).output();
    let _=fs::remove_file(&path);
    let out=out.map_err(|_|"調査を開始できません。")?;
    if !out.status.success(){return Err("実行に失敗しました。SQL 文、接続設定、認証情報をご確認ください。".into())}
    let s=String::from_utf8_lossy(&out.stdout);
    Ok(if s.trim().is_empty(){"該当データはありません。".into()}else{s.into_owned()})
}
pub(crate) fn open_web()->Result<String,String>{
    Command::new("explorer.exe").arg(native_lifecycle::local_base())
        .creation_flags(NO_WINDOW).spawn().map_err(|_|"ローカル画面を開けません。")?;
    Ok("ローカル画面を開きました。".into())
}
