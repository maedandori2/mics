// Framework-independent INI contract, derived from current Settings form.
use serde::{Deserialize,Serialize};
use std::{collections::BTreeMap,fs,path::Path};
#[derive(Clone,Serialize,Deserialize)]
pub(crate) struct Form{
 pub enabled:bool,pub display_name:String,pub agent_id:String,pub host:String,pub port:String,pub database:String,pub user:String,
 pub coordinator_url:String,pub interval_seconds:String,pub autostart:bool,pub password:String,pub sync_token:String,pub coordinator_token:String,
}
fn parse_ini(raw:&str)->BTreeMap<String,String>{
 let mut result=BTreeMap::new();let mut active=false;
 for line in raw.trim_start_matches('\u{feff}').lines(){
  let line=line.trim();
  if line.starts_with('['){active=line.eq_ignore_ascii_case("[mics]");continue}
  if !active||line.starts_with('#')||line.starts_with(';'){continue}
  if let Some((k,v))=line.split_once('='){result.insert(k.trim().to_ascii_lowercase(),v.trim().to_owned());}
 }
 result
}
pub(crate) fn read_ini(dir:&Path)->Result<String,String>{
 match fs::read_to_string(dir.join("mics.ini")){Ok(s)=>Ok(s),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(String::new()),Err(_)=>Err("設定ファイルを読み込めません。".into())}
}
pub(crate) fn form_from(raw:&str,autostart:bool)->Form{
 let m=parse_ini(raw);let get=|key:&str,default:&str|m.get(key).cloned().unwrap_or_else(||default.to_owned());
 Form{enabled:matches!(get("enabled","0").to_ascii_lowercase().as_str(),"1"|"true"),display_name:get("display_name",""),agent_id:get("agent_id","mics-backup-01"),host:get("host",""),port:get("port","3050"),database:get("database",""),user:get("user","READONLY"),coordinator_url:get("coordinator_url",""),interval_seconds:get("interval_seconds","30"),autostart,password:String::new(),sync_token:String::new(),coordinator_token:String::new()}
}
pub(crate) fn validate(f:&Form)->Result<(),String>{
 for v in [&f.display_name,&f.agent_id,&f.host,&f.port,&f.database,&f.user,&f.coordinator_url,&f.interval_seconds]{
  if v.chars().any(|c|c.is_control()){return Err("入力欄に改行や制御文字は使用できません。".into())}
 }
 if f.display_name.chars().count()>60{return Err("端末名は60文字以内で指定してください。".into())}
 if f.agent_id.len()<3||f.agent_id.len()>100||!f.agent_id.bytes().all(|b|b.is_ascii_alphanumeric()||b"-_".contains(&b)){return Err("予備機IDは半角英数字・ハイフン・アンダーバーで3～100文字にしてください。".into())}
 if f.port.trim().parse::<u16>().ok().filter(|p|*p>0).is_none(){return Err("接続ポートが正しくありません。".into())}
 if !f.interval_seconds.trim().parse::<u64>().ok().is_some_and(|n|(15..=3600).contains(&n)){return Err("基本同期間隔は15～3600秒で指定してください。".into())}
 if f.enabled{
  if [&f.host,&f.database,&f.user,&f.coordinator_url].iter().any(|s|s.trim().is_empty()){return Err("接続先の必須項目を入力してください。".into())}
  let u=url::Url::parse(f.coordinator_url.trim()).map_err(|_|"調整サーバーのURLが正しくありません。")?;
  if u.scheme()!="https"||u.host_str().is_none()||!u.username().is_empty()||u.password().is_some()||u.query().is_some()||u.fragment().is_some(){return Err("調整サーバーは認証情報やクエリを含まないHTTPSのURLを指定してください。".into())}
 }
 Ok(())
}
// Preserve unknown keys and sections; replace all known keys in [mics].
pub(crate) fn merge_ini(raw:&str,f:&Form)->String{
 let values:BTreeMap<&str,String>=BTreeMap::from([
 ("enabled",if f.enabled{"1"}else{"0"}.into()),("display_name",f.display_name.trim().into()),("agent_id",f.agent_id.trim().into()),("host",f.host.trim().into()),("port",f.port.trim().into()),("database",f.database.trim().into()),("user",f.user.trim().into()),("coordinator_url",f.coordinator_url.trim().into()),("interval_seconds",f.interval_seconds.trim().into())]);
 let mut lines=Vec::new();let mut active=false;let mut found=false;
 for original in raw.trim_start_matches('\u{feff}').lines(){
  let line=original.trim();
  if line.starts_with('['){active=line.eq_ignore_ascii_case("[mics]");lines.push(original.to_owned());
   if active&&!found{found=true;for (k,v) in &values{lines.push(format!("{k}={v}"));}}continue
  }
  if active&&!line.starts_with(';')&&!line.starts_with('#'){
   if let Some((k,_))=line.split_once('='){if values.contains_key(k.trim().to_ascii_lowercase().as_str()){continue}}
  }
  lines.push(original.to_owned());
 }
 if !found{lines.push("[mics]".into());for (k,v) in &values{lines.push(format!("{k}={v}"));}}
 format!("{}\n",lines.join("\n"))
}

#[cfg(test)] mod tests { use super::*;
 #[test] fn preserves_unknown_configuration_other_sections_and_secrets() {
  let raw="\u{feff}[mics]\nagent_id=old\nfirebird_connection_mode=persistent\n; comment\ninterval_seconds=30\n[other]\nkeep=value\n";
  let mut f=form_from(raw,false);f.agent_id="agent-02".into();f.password="never-store-in-ini".into();
  let result=merge_ini(raw,&f);assert!(result.contains("firebird_connection_mode=persistent"));assert!(result.contains("[other]\nkeep=value"));assert!(result.contains("agent_id=agent-02"));assert!(!result.contains("never-store-in-ini"));assert!(!result.contains("agent_id=old"));
 }
 #[test] fn validates_https_identity_and_port() {
  let mut f=form_from("",false);assert!(validate(&f).is_ok());f.port="0".into();assert!(validate(&f).is_err());f.port="3050".into();f.enabled=true;f.host="127.0.0.1".into();f.database="dummy".into();f.coordinator_url="http://localhost".into();assert!(validate(&f).is_err());f.coordinator_url="https://example.invalid/api".into();assert!(validate(&f).is_ok());
 }
}
