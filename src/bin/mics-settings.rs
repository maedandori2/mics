#![cfg_attr(windows, windows_subsystem = "windows")]
#[path="../native_form.rs"] mod native_form;
#[cfg(windows)] #[path="../credentials.rs"] mod credentials;
#[cfg(windows)] #[path="../native_lifecycle.rs"] mod native_lifecycle;
#[cfg(windows)] #[path="../native_settings_ops.rs"] mod native_settings_ops;
#[cfg(any(windows,test))] #[path="../traffic.rs"] mod traffic;
#[cfg(any(windows,test))] #[path="../firebird_telemetry.rs"] mod firebird_telemetry;
#[cfg(any(windows,test))] #[path="../native_traffic.rs"] mod native_traffic;
#[cfg(windows)]
#[allow(deprecated)] // Win32 WM_TIMER avoids a library animation thread waking every 1 ms.
fn main(){
    use native_windows_gui as nwg;
    use native_form::{Form,form_from,read_ini};
    use native_settings_ops as ops;
    use std::{cell::{Cell,RefCell},rc::Rc,sync::mpsc,thread,path::PathBuf};
    if std::env::args().any(|arg|arg=="--settings-version"){println!("{}",env!("CARGO_PKG_VERSION"));return}
    #[cfg(feature="native-ci-loopback")]
    if std::env::args().any(|arg|arg=="--native-self-test"){
        if let Err(e)=native_self_test(){eprintln!("NATIVE_SELF_TEST_FAILED {e}");std::process::exit(1)}
        println!("NATIVE_SELF_TEST_OK");return
    }
    nwg::init().expect("設定画面を初期化できません。");
    nwg::Font::set_global_family("Meiryo UI").expect("フォントを設定できません。");
    let root=match native_lifecycle::root(){Ok(v)=>v,Err(e)=>{nwg::error_message("MICS 設定",&e);return}};
    let raw=match read_ini(&root){Ok(v)=>v,Err(e)=>{nwg::error_message("MICS 設定",&e);return}};
    let old=form_from(&raw,ops::startup_enabled(&root));
    fn button(parent:&nwg::Window,t:&str,x:i32,y:i32,w:i32)->nwg::Button{
        let mut v=nwg::Button::default();nwg::Button::builder().text(t).parent(parent).position((x,y)).size((w,30)).build(&mut v).unwrap();v
    }
    fn label(parent:&nwg::Window,t:&str,x:i32,y:i32,w:i32)->nwg::Label{
        let mut v=nwg::Label::default();nwg::Label::builder().text(t).parent(parent).position((x,y)).size((w,24)).build(&mut v).unwrap();v
    }
    fn input(parent:&nwg::Window,t:&str,x:i32,y:i32,w:i32,password:bool)->nwg::TextInput{
        let mut v=nwg::TextInput::default();nwg::TextInput::builder().text(t).parent(parent).position((x,y)).size((w,28)).password(password.then_some('*')).build(&mut v).unwrap();v
    }
    fn check(parent:&nwg::Window,t:&str,x:i32,y:i32,w:i32,checked:bool)->nwg::CheckBox{
        let mut v=nwg::CheckBox::default();nwg::CheckBox::builder().text(t).parent(parent).position((x,y)).size((w,28))
            .check_state(if checked{nwg::CheckBoxState::Checked}else{nwg::CheckBoxState::Unchecked}).build(&mut v).unwrap();v
    }
    fn is_checked(c:&nwg::CheckBox)->bool{c.check_state()==nwg::CheckBoxState::Checked}
    let mut window=nwg::Window::default();nwg::Window::builder().flags(nwg::WindowFlags::WINDOW|nwg::WindowFlags::VISIBLE).size((940,640)).position((40,40))
        .title("MICS｜Native 設定").build(&mut window).unwrap();
    let status=Rc::new(label(&window,"稼働状況：確認中",20,12,900));
    let _left=label(&window,"一般設定・接続設定・認証情報・同期設定",20,87,550);
    let _right=label(&window,"端末・起動設定・エージェント操作",610,87,315);
    let sql_tab=button(&window,"データベース調査",20,45,180);
    let stats_tab=button(&window,"通信統計",214,45,130);
    let mut input_labels=Vec::new();let mut fields=Vec::new();
    for (index,(name,value)) in [
        ("端末名",old.display_name),("予備機識別番号（ID）",old.agent_id),("Firebird サーバー",old.host),
        ("接続ポート",old.port),("データベースのパス",old.database),("接続ユーザー",old.user),
        ("調整サーバーの URL",old.coordinator_url),("基本同期間隔（秒）",old.interval_seconds),
    ].into_iter().enumerate(){
        let y=119+index as i32*38;input_labels.push(label(&window,name,20,y+3,196));
        fields.push(input(&window,&value,220,y,366,false));
    }
    let fields=Rc::new(fields);
    let mut secret_labels=Vec::new();let mut secrets=Vec::new();
    for (index,name) in ["データベースのパスワード","データ同期用トークン","予備機認証用トークン"].into_iter().enumerate(){
        let y=425+index as i32*35;secret_labels.push(label(&window,name,20,y+2,196));secrets.push(input(&window,"",220,y,366,true));
    }
    let secrets=Rc::new(secrets);
    let reveal=check(&window,"入力した認証情報を表示",220,532,340,false);
    let _vault_note=label(&window,"空欄の場合は保存済みの認証情報を保持します。",20,565,565);
    let vault=Rc::new(label(&window,if credentials::configured(){"Windows DPAPI：保存済み"}else{"Windows DPAPI：未設定"},20,590,320));
    let enable=Rc::new(check(&window,"予備機を有効にする",610,120,305,old.enabled));
    let auto=Rc::new(check(&window,"Windows 起動時に自動起動",610,155,305,old.autostart));
    let web=button(&window,"ローカル画面を開く",610,195,305);
    let start=button(&window,"起動",610,235,94);let stop=button(&window,"停止",714,235,94);let restart=button(&window,"再起動",818,235,97);
    let test=button(&window,"接続テスト・端末登録",610,276,305);
    let aliases=button(&window,"別名・状態色を同期",610,317,305);
    let _schedule_note=label(&window,"予定取得：稼働 20 秒 / 待機・閲覧 100 秒",610,357,315);
    let _update_note=label(&window,"自動更新：無効（2 EXE 構成）",610,390,315);
    let _update_note2=label(&window,"更新は担当者が手動で実施してください。",610,418,315);
    let feedback=Rc::new(label(&window,"準備完了",610,453,315));
    let save=button(&window,"設定を保存",610,535,305);
    let save_restart=button(&window,"保存して再起動",610,575,195);
    let close=button(&window,"閉じる",815,575,100);

    let mut sql_window=nwg::Window::default();nwg::Window::builder().size((790,570)).position((80,80))
        .title("データベース調査（読み取り専用）").flags(nwg::WindowFlags::WINDOW).build(&mut sql_window).unwrap();
    let sql_window=Rc::new(sql_window);
    let _sql_label=label(&sql_window,"読み取り専用 SELECT 文のみ（最大10件）",20,18,740);
    let mut query=nwg::TextBox::default();nwg::TextBox::builder().parent(&*sql_window).text("SELECT FIRST 10 * FROM PARTS")
        .position((20,45)).size((740,110)).build(&mut query).unwrap();
    let sql_run=button(&sql_window,"SQL を実行",20,170,225);let sql_export=button(&sql_window,"全テーブルの先頭10件を保存",255,170,330);
    let mut sql_out=nwg::TextBox::default();nwg::TextBox::builder().parent(&*sql_window).text("実行結果と保存状況がここに表示されます。")
        .position((20,215)).size((740,320)).limit(1_000_000).readonly(true).build(&mut sql_out).unwrap();let sql_out=Rc::new(sql_out);

    let mut stats_window=nwg::Window::default();nwg::Window::builder().size((900,630)).position((60,60))
        .title("通信統計（日本時間）").flags(nwg::WindowFlags::WINDOW).build(&mut stats_window).unwrap();
    let stats_window=Rc::new(stats_window);
    let today=button(&stats_window,"今日",20,20,90);let week=button(&stats_window,"7日間",120,20,90);let month=button(&stats_window,"30日間",220,20,90);
    let refresh=button(&stats_window,"更新",335,20,95);let csv=button(&stats_window,"CSVを保存",445,20,135);
    let mut stats_out=nwg::TextBox::default();nwg::TextBox::builder().parent(&*stats_window).text("通信統計を取得します。")
        .position((20,65)).size((855,530)).limit(2_000_000).readonly(true).build(&mut stats_out).unwrap();let stats_out=Rc::new(stats_out);
    let stats_days=Rc::new(Cell::new(1_u64));
    let stats_visible=Rc::new(Cell::new(false));
    let stats_data=Rc::new(RefCell::new(None::<serde_json::Value>));

    // Only one background operation can run per Settings window. Networking,
    // SQL and graceful shutdown never run on the UI dispatcher.
    enum Operation{Status,Start,Stop,Restart,Web,Test,Aliases,Sql(Option<String>),Save(Form,bool),Stats(u64)}
    #[derive(Clone,Copy,PartialEq)]enum Kind{Status,Message,Sql,Save,Stats}
    struct Reply{kind:Kind,value:Result<String,String>,stats:Option<serde_json::Value>,saved:bool}
    fn work(root:&std::path::Path,op:Operation)->Reply{
        let (kind,value)=match op{
            Operation::Status=>(Kind::Status,Ok(ops::status_label(root))),
            Operation::Start=>(Kind::Message,native_lifecycle::start(root)),
            Operation::Stop=>(Kind::Message,native_lifecycle::stop(root)),
            Operation::Restart=>(Kind::Message,native_lifecycle::restart(root)),
            Operation::Web=>(Kind::Message,ops::open_web()),
            Operation::Test=>(Kind::Message,ops::test_connection(root)),
            Operation::Aliases=>(Kind::Message,ops::sync_aliases()),
            Operation::Sql(query)=>(Kind::Sql,ops::inspect_sql(root,query)),
            Operation::Save(form,restart)=>{
                let result=ops::save(root,&form);
                let saved=result.is_ok();
                let value=result.and_then(|_|{
                    if restart{native_lifecycle::restart(root).map(|s|format!("設定を保存しました。{s}"))
                        .map_err(|e|format!("設定は保存されましたが、再起動を完了できません。{e}"))}
                    else{Ok("設定を保存しました。再起動すると適用されます。".into())}
                });
                return Reply{kind:Kind::Save,value,stats:None,saved}
            },
            Operation::Stats(days)=>{let data=native_traffic::snapshot(days);return Reply{kind:Kind::Stats,value:Ok(native_traffic::format(&data)),stats:Some(data),saved:false}}
        };
        Reply{kind,value,stats:None,saved:false}
    }
    let mut notice=nwg::Notice::default();nwg::Notice::builder().parent(&window).build(&mut notice).unwrap();
    let notice_sender=notice.sender();let notice_handle=notice.handle.clone();
    let (reply_tx,reply_rx)=mpsc::channel::<Reply>();let reply_rx=Rc::new(RefCell::new(reply_rx));
    let busy=Rc::new(Cell::new(false));
    let submit:Rc<dyn Fn(Operation)>=Rc::new({
        let busy=busy.clone();let root:PathBuf=root.clone();let feedback=feedback.clone();
        move|op|{if busy.get(){return}busy.set(true);
            let (tx,sender,root)=(reply_tx.clone(),notice_sender.clone(),root.clone());
            if !matches!(&op,Operation::Status|Operation::Stats(_)){feedback.set_text("処理中…");}
            thread::spawn(move||{let response=work(&root,op);let _=tx.send(response);sender.notice();});
        }
    });
    let sql_handler=nwg::full_bind_event_handler(&sql_window.handle,{
        let sql_window=sql_window.clone();let submit=submit.clone();let busy=busy.clone();let sql_out=sql_out.clone();
        move|event,_,handle|{
            if event==nwg::Event::OnWindowClose{sql_window.set_visible(false);return}
            if event!=nwg::Event::OnButtonClick||busy.get(){return}
            if handle==sql_run.handle{sql_out.set_text("処理中…");submit(Operation::Sql(Some(query.text())))}
            else if handle==sql_export.handle{sql_out.set_text("処理中…");submit(Operation::Sql(None))}
        }
    });
    let stats_handler=nwg::full_bind_event_handler(&stats_window.handle,{
        let stats_window=stats_window.clone();let visible=stats_visible.clone();let days=stats_days.clone();let last=stats_data.clone();
        let submit=submit.clone();let busy=busy.clone();let root=root.clone();
        move|event,_,handle|{
            if event==nwg::Event::OnWindowClose{stats_window.set_visible(false);visible.set(false);return}
            if event!=nwg::Event::OnButtonClick||busy.get(){return}
            if handle==today.handle{days.set(1)}else if handle==week.handle{days.set(7)}else if handle==month.handle{days.set(30)}
            else if handle==csv.handle{
                if let Some(data)=last.borrow().as_ref(){match native_traffic::export(&root,data){Ok(t)=>nwg::simple_message("通信統計",&t),Err(e)=>nwg::error_message("通信統計",&e)};}return
            }else if handle!=refresh.handle{return}
            submit(Operation::Stats(days.get()));
        }
    });
    let mut timer=nwg::Timer::default();nwg::Timer::builder().parent(&window).interval(5000).stopped(false).build(&mut timer).unwrap();
    let timer_handle=timer.handle.clone();
    let handler=nwg::full_bind_event_handler(&window.handle,{
        let submit=submit.clone();let busy=busy.clone();let fields=fields.clone();let secrets=secrets.clone();let vault=vault.clone();
        let enable=enable.clone();let auto=auto.clone();let status=status.clone();let feedback=feedback.clone();
        let sql_window=sql_window.clone();let sql_out=sql_out.clone();let reply_rx=reply_rx.clone();
        let stats_window=stats_window.clone();let stats_out=stats_out.clone();let stats_days=stats_days.clone();
        let visible=stats_visible.clone();let last=stats_data.clone();let ticks=Cell::new(0_u32);let last_tick=Cell::new(std::time::Instant::now());
        move|event,_,handle|{
            if event==nwg::Event::OnWindowClose{
                if busy.get(){nwg::simple_message("MICS 設定","処理の完了をお待ちください。");return}
                nwg::stop_thread_dispatch();return
            }
            if event==nwg::Event::OnTimerTick && handle==timer_handle{
                if last_tick.get().elapsed()<std::time::Duration::from_secs(5){return}
                last_tick.set(std::time::Instant::now());ticks.set(ticks.get().wrapping_add(1));
                if busy.get(){return}
                if ticks.get()%3==0{submit(Operation::Status)}else if visible.get(){submit(Operation::Stats(stats_days.get()))}
                return
            }
            if event==nwg::Event::OnNotice && handle==notice_handle{
                let Ok(reply)=reply_rx.borrow().try_recv() else{return};busy.set(false);
                if reply.saved{for field in secrets.iter(){field.set_text("")}
                    vault.set_text(if credentials::configured(){"Windows DPAPI：保存済み"}else{"Windows DPAPI：未設定"});}
                match (reply.kind,reply.value){
                    (Kind::Status,Ok(text))=>status.set_text(&text),
                    (Kind::Stats,Ok(text))=>{if *last.borrow()!=reply.stats{stats_out.set_text_unix2dos(&text.replace("\r\n","\n"));*last.borrow_mut()=reply.stats;}},
                    (Kind::Sql,result)=>{sql_out.set_text(&result.unwrap_or_else(|e|e));},
                    (Kind::Save,Ok(text))=>{feedback.set_text("設定保存完了");nwg::simple_message("MICS 設定",&text);submit(Operation::Status);},
                    (_,Ok(text))=>{feedback.set_text("処理完了");nwg::simple_message("MICS 設定",&text);submit(Operation::Status);},
                    (_,Err(e))=>{feedback.set_text("処理に失敗しました。");nwg::error_message("MICS 設定",&e);}
                }
                return
            }
            if event==nwg::Event::OnTextInput {
                if fields.iter().chain(secrets.iter()).any(|field|field.handle==handle){feedback.set_text("未保存の変更があります")}
                return
            }
            if event!=nwg::Event::OnButtonClick{return}
            if handle==enable.handle||handle==auto.handle{feedback.set_text("未保存の変更があります");return}
            if handle==sql_tab.handle{sql_window.set_visible(true);return}
            if handle==stats_tab.handle{stats_window.set_visible(true);visible.set(true);submit(Operation::Stats(stats_days.get()));return}
            if handle==reveal.handle{for field in secrets.iter(){field.set_password_char(if is_checked(&reveal){None}else{Some('*')})}return}
            if busy.get(){return}
            if handle==close.handle{nwg::stop_thread_dispatch()}
            else if handle==start.handle{submit(Operation::Start)}
            else if handle==stop.handle{submit(Operation::Stop)}
            else if handle==restart.handle{submit(Operation::Restart)}
            else if handle==web.handle{submit(Operation::Web)}
            else if handle==test.handle{submit(Operation::Test)}
            else if handle==aliases.handle{submit(Operation::Aliases)}
            else if handle==save.handle||handle==save_restart.handle{
                let f=Form{enabled:is_checked(&enable),display_name:fields[0].text(),agent_id:fields[1].text(),host:fields[2].text(),
                    port:fields[3].text(),database:fields[4].text(),user:fields[5].text(),coordinator_url:fields[6].text(),
                    interval_seconds:fields[7].text(),autostart:is_checked(&auto),password:secrets[0].text(),sync_token:secrets[1].text(),coordinator_token:secrets[2].text()};
                submit(Operation::Save(f,handle==save_restart.handle));
            }
        }
    });
    submit(Operation::Status);
    nwg::dispatch_thread_events();
    nwg::unbind_event_handler(&handler);nwg::unbind_event_handler(&sql_handler);nwg::unbind_event_handler(&stats_handler);
}
#[cfg(not(windows))]
fn main(){eprintln!("設定 requires Windows.");}

#[cfg(all(windows,feature="native-ci-loopback"))]
fn native_self_test()->Result<(),String>{
    use std::{time::{Duration,Instant},thread};
    let root=native_lifecycle::root()?;
    // Only run in an explicitly marked temporary fixture with disabled config.
    if std::env::var("MICS_NATIVE_TEST").as_deref()!=Ok("isolated") {
        return Err("isolated fixture required".into())
    }
    let f=native_form::form_from(&native_form::read_ini(&root)?,false);
    if f.enabled||!f.coordinator_url.is_empty(){return Err("fixture must be offline and disabled".into())}
    let wait_ready=||->Result<u32,String>{
        let start=Instant::now();
        while start.elapsed()<Duration::from_secs(30){
            let status=native_settings_ops::status();
            if status["ok"]==true && status["mode"]=="MIRROR_ONLY"{
                let pid=native_lifecycle::current_pid(&root).ok_or("missing native PID")?;
                if status["pid"].as_u64()==Some(pid as u64){return Ok(pid)}
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err("local server readiness timeout".into())
    };
    let result=(||{
        // Test vault format / DPAPI under this temporary profile path, not an
        // existing company user's credential file.
        let sample=credentials::Credentials{db_password:"fixture-db".into(),mics_sync_token:"fixture-sync".into(),coordinator_token:"fixture-coordinator".into()};
        credentials::save(&sample)?;let loaded=credentials::load()?;
        if loaded.db_password!=sample.db_password||loaded.mics_sync_token!=sample.mics_sync_token||loaded.coordinator_token!=sample.coordinator_token{
            return Err("DPAPI roundtrip failed".into())
        }
        native_lifecycle::start(&root)?;let first=wait_ready()?;
        let local=ureq::AgentBuilder::new().timeout(Duration::from_secs(3)).build();
        for route in ["/","/manifest.webmanifest","/sw.js"] {
            let response=local.get(&format!("{}{route}",native_lifecycle::local_base())).call().map_err(|_|"local web asset failed")?;
            if response.status()!=200||response.into_string().map(|s|s.is_empty()).unwrap_or(true){return Err("missing local web/PWA asset".into())}
        }
        for route in ["/api/machines","/api/schedule","/api/change-schedule"]{
            let data:serde_json::Value=local.get(&format!("{}{route}",native_lifecycle::local_base())).call().map_err(|_|"local data endpoint failed")?.into_json().map_err(|_|"local data JSON failed")?;
            if !data.is_object(){return Err("local data endpoint schema failed".into())}
        }
        native_lifecycle::start(&root)?;if wait_ready()?!=first{return Err("duplicate Core".into())}
        let state:serde_json::Value=ureq::get(&format!("{}/api/web-version",native_lifecycle::local_base()))
            .call().map_err(|_|"web version endpoint failed")?.into_json().map_err(|_|"web version JSON failed")?;
        if state["web_update_supported"]!=false||state["status"]!="disabled"{return Err("updates not disabled".into())}
        native_lifecycle::restart(&root)?;if wait_ready()?==first{return Err("Core did not restart".into())}
        Ok(())
    })();
    let stopped=native_lifecycle::stop(&root).map(|_|());
    result.and(stopped)
}
