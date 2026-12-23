//! Direct native Core lifecycle. No Launcher, no A/B slots or image-wide taskkill.
use serde::{Deserialize,Serialize};
use std::{fs::{self,File,OpenOptions},io::Write,path::{Path,PathBuf},process::Command,
    os::windows::{ffi::OsStringExt,fs::OpenOptionsExt,process::CommandExt},sync::OnceLock,time::{Duration,Instant},thread};
use windows_sys::Win32::Foundation::{CloseHandle,FILETIME,HANDLE};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess,GetProcessTimes,OpenProcess,QueryFullProcessImageNameW,WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION,PROCESS_SYNCHRONIZE
};
const NO_WINDOW:u32=0x08000000;
const RUN_RECEIPT:&str="core-native-process.json";
const DRAIN_RECEIPT:&str="core-native-drain.json";
const CORE_LOCK:&str="core-process.lock";
#[cfg(feature="native-ci-loopback")] const LOCAL_PORT:u16=48787;
#[cfg(not(feature="native-ci-loopback"))] const LOCAL_PORT:u16=8787;
pub(crate) fn local_base()->String{format!("http://127.0.0.1:{LOCAL_PORT}")}
#[derive(Clone,Copy,Debug,Deserialize,Serialize,PartialEq,Eq)]
struct Identity {pid:u32, created:u64}
static CURRENT:OnceLock<Identity>=OnceLock::new();
fn data(root:&Path,name:&str)->PathBuf{root.join("data").join(name)}
pub(crate) fn root()->Result<PathBuf,String>{
    std::env::current_exe().ok().and_then(|p|p.parent().map(PathBuf::from)).ok_or_else(||"実行ファイルの場所を確認できません。".into())
}
fn identity(handle:HANDLE,pid:u32)->Result<Identity,String>{
    let mut created=FILETIME{dwLowDateTime:0,dwHighDateTime:0};
    let mut exit=created;
    let mut kernel=created;
    let mut user=created;
    if unsafe{GetProcessTimes(handle,&mut created,&mut exit,&mut kernel,&mut user)}==0 {
        return Err("プロセスの開始時刻を取得できません。".into())
    }
    Ok(Identity{pid,created:((created.dwHighDateTime as u64)<<32)|(created.dwLowDateTime as u64)})
}
fn exclusive_lock(root:&Path)->Result<File,String>{
    fs::create_dir_all(root.join("data")).map_err(|_|"データフォルダーを作成できません。")?;
    OpenOptions::new().read(true).write(true).create(true).share_mode(0).open(data(root,CORE_LOCK))
        .map_err(|_|"このフォルダーで別の Core が稼働中か、ファイルにアクセスできません。".into())
}
fn read(path:&Path)->Option<Identity>{serde_json::from_slice(&fs::read(path).ok()?).ok()}
fn write(path:&Path,value:Identity)->Result<(),String>{
    let tmp=path.with_extension(format!("{}.tmp",std::process::id()));
    let result=(||->std::io::Result<()>{
        let mut file=OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(&serde_json::to_vec(&value).map_err(std::io::Error::other)?)?;
        file.sync_all()?;drop(file);fs::rename(&tmp,path)
    })();
    if result.is_err(){let _=fs::remove_file(&tmp);}
    result.map_err(|_|"Core の管理ファイルを書き込めません。".into())
}
pub(crate) struct CoreRun {id:Identity,root:PathBuf,_lock:File}
impl CoreRun {
    pub(crate) fn acquire()->Result<Self,String>{
        let root=root()?;
        let lock=exclusive_lock(&root)?;
        let id=identity(unsafe{GetCurrentProcess()},std::process::id())?;
        let _=fs::remove_file(data(&root,DRAIN_RECEIPT));
        write(&data(&root,RUN_RECEIPT),id)?;
        CURRENT.set(id).map_err(|_|"Core の管理情報を初期化できません。")?;
        Ok(Self{id,root,_lock:lock})
    }
}
impl Drop for CoreRun {
    fn drop(&mut self){
        // Drop still holds the installation lock; never remove a successor's file.
        for name in [RUN_RECEIPT,DRAIN_RECEIPT] {
            let path=data(&self.root,name);
            if read(&path)==Some(self.id){let _=fs::remove_file(path);}
        }
    }
}
pub(crate) fn drain_requested()->bool{
    let Some(id)=CURRENT.get().copied() else{return false};
    root().ok().and_then(|p|read(&data(&p,DRAIN_RECEIPT)))==Some(id)
}
struct Process(HANDLE);
impl Drop for Process{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
impl Process{
    fn open(root:&Path,id:Identity)->Result<Self,String>{
        let h=unsafe{OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|PROCESS_SYNCHRONIZE,0,id.pid)};
        if h.is_null(){return Err("Core プロセスを確認できません。".into())}
        let process=Self(h);
        if identity(h,id.pid)?!=id{return Err("Core プロセスの識別情報が一致しません。".into())}
        let mut buf=vec![0_u16;32768];let mut len=buf.len() as u32;
        if unsafe{QueryFullProcessImageNameW(h,0,buf.as_mut_ptr(),&mut len)}==0{
            return Err("Core の実行ファイルを確認できません。".into())
        }
        let path=PathBuf::from(std::ffi::OsString::from_wide(&buf[..len as usize]));
        let expected=fs::canonicalize(root.join("mics-core.exe")).map_err(|_|"Core ファイルが見つかりません。")?;
        let actual=fs::canonicalize(path).map_err(|_|"Core の実行ファイルを確認できません。")?;
        if !actual.to_string_lossy().eq_ignore_ascii_case(&expected.to_string_lossy()){
            return Err("別のプログラムです。停止や再起動は行いません。".into())
        }
        Ok(process)
    }
    fn exited(&self,timeout_ms:u32)->bool{(unsafe{WaitForSingleObject(self.0,timeout_ms)})==0}
}
pub(crate) fn start(root:&Path)->Result<String,String>{
    if let Some(id)=read(&data(root,RUN_RECEIPT)){
        if let Ok(process)=Process::open(root,id){
            if !process.exited(0){return Ok("すでに起動しています。".into())}
        }
    }
    // Check the same lock as Core, including older installations. Fail closed
    // rather than running a second copy or stealing another instance's port.
    drop(exclusive_lock(root)?);
    if std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127,0,0,1],LOCAL_PORT)),Duration::from_millis(250)).is_ok(){
        return Err("ローカル画面のポートを別のプログラムが使用しています。".into())
    }
    let exe=root.join("mics-core.exe");
    let mut child=Command::new(exe).current_dir(root).creation_flags(NO_WINDOW).spawn()
        .map_err(|_|"Core を起動できません。")?;
    let deadline=Instant::now()+Duration::from_secs(25);
    let local=ureq::AgentBuilder::new().timeout(Duration::from_secs(1)).build();
    while Instant::now()<deadline {
        if child.try_wait().map_err(|_|"Core の状態を確認できません。")?.is_some(){
            return Err("Core が終了しました。設定と起動ログを確認してください。".into())
        }
        if let Some(id)=read(&data(root,RUN_RECEIPT)).filter(|v|v.pid==child.id()) {
            if Process::open(root,id).is_ok(){
                if let Ok(response)=local.get(&format!("{}/api/status",local_base())).call(){
                    if response.into_json::<serde_json::Value>().ok().is_some_and(|v|v["ok"]==true&&v["pid"].as_u64()==Some(id.pid as u64)){
                        return Ok("Core を起動しました。".into())
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(250))
    }
    Err("起動を要求しましたが、Core の状態を確認できません。再試行前に稼働状況を確認してください。".into())
}
pub(crate) fn stop(root:&Path)->Result<String,String>{
    let current=read(&data(root,RUN_RECEIPT)).and_then(|id|Process::open(root,id).ok().map(|p|(id,p)));
    let Some((id,p))=current else {
        // A stale PID file is not authority to kill any process.
        drop(exclusive_lock(root)?);return Ok("Core は停止しています。".into())
    };
    if p.exited(0){return Ok("Core は停止しています。".into())}
    write(&data(root,DRAIN_RECEIPT),id)?;
    if !p.exited(60_000){
        return Err("Core の終了を待機中です。処理が完了するまで再起動しません。".into())
    }
    Ok("Core を停止しました。".into())
}
pub(crate) fn restart(root:&Path)->Result<String,String>{stop(root)?;start(root)}
pub(crate) fn current_pid(root:&Path)->Option<u32>{let id=read(&data(root,RUN_RECEIPT))?;Process::open(root,id).ok().filter(|p|!p.exited(0)).map(|_|id.pid)}

#[cfg(test)] mod tests {
    use super::*;
    fn scratch()->PathBuf{
        let p=std::env::temp_dir().join(format!("mics-native-life-{}-{}",std::process::id(),chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()));
        fs::create_dir_all(&p).unwrap();p
    }
    #[test]fn exclusive_installation_lock_prevents_duplicate_core(){
        let p=scratch();let guard=exclusive_lock(&p).unwrap();
        assert!(exclusive_lock(&p).is_err());drop(guard);
        assert!(exclusive_lock(&p).is_ok());fs::remove_dir_all(p).unwrap();
    }
    #[test]fn receipt_contains_creation_time_and_wrong_executable_is_rejected(){
        let p=scratch();let id=identity(unsafe{GetCurrentProcess()},std::process::id()).unwrap();
        fs::create_dir_all(p.join("data")).unwrap();
        let path=data(&p,RUN_RECEIPT);write(&path,id).unwrap();assert_eq!(read(&path),Some(id));
        let stale=Identity{created:id.created.wrapping_add(1),..id};
        assert!(Process::open(&p,stale).is_err());
        assert!(Process::open(&p,id).is_err()); // expected executable doesn't exist
        fs::remove_dir_all(p).unwrap();
    }
}
