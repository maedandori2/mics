//! Independent, opt-in web releases. No Firebird, lease or Core restart.
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::{fs,path::{Path,PathBuf}};
const API:u64=1;
const REQUIRED:[&str;9]=["index.html","change-schedule.html","status-colors.html","change-aliases.html","assets/compat.js","assets/compiled-expressions.js","css/tailwind-generated.css","js/vanilla-runtime.js","js/dashboard-app.js"];
#[derive(Default,Debug,Clone,Serialize,Deserialize)]
struct Selection {current:Option<String>,previous:Option<String>,#[serde(default)] applied_id:Option<i64>}
fn version(s:&str)->Option<(u64,u64,u64)>{
    if s.len()>30{return None}
    let parts:Vec<_>=s.split('.').collect();
    if parts.len()!=3||parts.iter().any(|p|p.is_empty()||!p.bytes().all(|b|b.is_ascii_digit())||(p.len()>1&&p.starts_with('0'))){return None}
    Some((parts[0].parse().ok()?,parts[1].parse().ok()?,parts[2].parse().ok()?))
}
fn root()->PathBuf{std::env::current_exe().ok().and_then(|p|p.parent().map(Path::to_path_buf)).unwrap_or_else(||PathBuf::from("."))}
fn read_json(path:&Path)->Value{fs::read(path).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default()}
fn state(root:&Path)->Selection{serde_json::from_value(read_json(&root.join("data/web-active.json"))).unwrap_or_default()}
fn valid_bundle(dir:&Path,v:&str)->bool{
    if version(v).is_none(){return false}
    let m=read_json(&dir.join("web-manifest.json"));
    m["web_version"].as_str()==Some(v)&&m["api_version"].as_u64()==Some(API)
        &&m["min_core"].as_str().and_then(version).zip(version(env!("CARGO_PKG_VERSION"))).is_some_and(|(a,b)|a<=b)
        &&REQUIRED.iter().all(|f|fs::metadata(dir.join(f)).is_ok_and(|m|m.is_file()&&m.len()>0))
}
pub fn explicit_dir(www:&Path,prefix:&str)->Option<PathBuf>{
    let v=prefix.strip_prefix("web-v")?;
    version(v)?;
    let p=www.join(prefix);
    valid_bundle(&p,v).then_some(p)
}
fn selected(root:&Path)->Option<String>{
    let s=state(root);
    // None explicitly selects the bundled UI, even if rollback history exists.
    s.current.as_ref()?;
    [s.current,s.previous].into_iter().flatten().find(|v|explicit_dir(&root.join("www"),&format!("web-v{v}")).is_some())
}
pub fn active_dir(www:&Path)->Option<(String,PathBuf)>{
    let v=selected(www.parent()?)?;
    let prefix=format!("web-v{v}");
    let dir=explicit_dir(www,&prefix)?;
    Some((prefix,dir))
}
pub fn generation()->String{selected(&root()).map(|v|format!("web-v{v}")).unwrap_or_else(||format!("vue-v{}",env!("CARGO_PKG_VERSION")))}
pub fn status()->Value{
    let root=root();
    let s=state(&root);
    json!({"web_version":selected(&root),"web_previous_version":s.previous,
        "web_update_supported":false,"generation":generation(),"status":"disabled","command_id":null})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn versions_are_path_safe(){assert_eq!(version("1.2.3"),Some((1,2,3)));for v in ["../1.2.3","1.2.3.exe","01.2.3","1.2","1.2.3/"]{assert!(version(v).is_none())}}
    #[test]fn invalid_prefix_is_not_a_web_directory(){assert!(explicit_dir(Path::new("."),"web-v../").is_none());assert!(explicit_dir(Path::new("."),"vue-v1.0.0").is_none())}
}
