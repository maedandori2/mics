//! Local aggregate traffic view, using exactly the same counters as Core.
use serde_json::Value;
use std::{fmt::Write as _,fs,path::Path};
const LABELS:&[(&str,&str)]=&[
 ("worker_http","Worker HTTP試行（WS接続含む）"),("worker_http_response","Worker HTTP応答"),
 ("ws_attempt","WebSocket送信試行"),("ws_sent","WebSocket送信"),("ws_received","WebSocket受信"),
 ("ws_connected","WebSocket接続成功"),("ws_handshake","WebSocket接続試行"),
 ("turso_requests","Turso HTTP試行（確認済み）"),("turso_responses","Turso HTTP応答"),
 ("turso_http_ok","Turso HTTP成功"),("turso_pipeline_ok","Tursoパイプライン成功"),
 ("turso_receipt_missing","Turso通信数不明（操作数）"),("firebird_reads","Firebird読取処理"),
 ("avg_ms","Firebird平均応答 ms"),("github_http","GitHub HTTP試行"),
 ("http_error","HTTPエラー"),("ws_error","WSエラー"),("firebird_error","Firebirdエラー")];
const COLUMNS:&[&str]=&["worker_http","ws_sent","ws_received","turso_requests","turso_receipt_missing","firebird_reads","avg_ms","github_http"];
const FB_COLUMNS:&[(&str,&str)]=&[("opens","接続"),("open_failures","接続失敗"),("reconnects","再接続"),
 ("sql","SQL"),("sql_failures","SQL失敗"),("sql_avg_ms","平均ms"),("sql_p95_bound_ms","P95上限ms"),
 ("transactions_ok","Tx成功"),("transactions_failed","Tx失敗"),("realtime","リアルタイム読取"),
 ("realtime_failed","読取失敗"),("realtime_avg_ms","読取平均ms"),("timeouts","タイムアウト"),
 ("cache_hits","キャッシュヒット"),("cache_misses","キャッシュミス"),("cache_hit_rate","キャッシュヒット率")];
fn n(c:&Value,k:&str)->u64{
    if k=="avg_ms"{let count=c["firebird_reads"].as_u64().unwrap_or(0);if count==0{return 0}
        return (c["firebird_ms"].as_u64().unwrap_or(0) as f64/count as f64).round() as u64}
    c[k].as_u64().unwrap_or(0)
}
fn num(c:&Value,k:&str)->String{
    if let Some(n)=c[k].as_u64(){n.to_string()}
    else if let Some(x)=c[k].as_f64(){format!("{:.1}",if k=="cache_hit_rate"{x*100.0}else{x})+if k=="cache_hit_rate"{"%"}else{""}}
    else{"—".into()}
}
pub(crate) fn snapshot(days:u64)->Value{
    let mut value=crate::traffic::snapshot(days);
    value["firebird"]=crate::firebird_telemetry::snapshot(days);value
}
pub(crate) fn format(data:&Value)->String{
    let mut s=String::from("通信統計（日本時間）\r\n端末の試行・確認済み応答のみ。請求値ではなく、不明は別集計です。\r\n\r\n");
    for (key,name) in LABELS{
        let _=writeln!(s,"{name}：{}",n(&data["totals"],key));
    }
    let _=writeln!(s,"DO換算目安（請求値ではない）：{}",n(&data["totals"],"ws_received").saturating_add(19)/20);
    s.push_str("\r\n【時間別通信】 時刻 | Worker HTTP | WS送信 | WS受信 | Turso HTTP | Turso不明 | Firebird読取 | 平均ms | GitHub HTTP\r\n");
    if let Some(hours)=data["hours"].as_array(){for hour in hours.iter().rev(){
        let _=write!(s,"{}",hour["hour"].as_str().unwrap_or("—"));
        for key in COLUMNS{let _=write!(s," | {}",n(&hour["counts"],key));}s.push_str("\r\n");
    }}
    s.push_str("\r\n【操作別通信】 操作 | Worker HTTP | WS送信 | WS受信 | Turso HTTP | Turso不明 | エラー\r\n");
    if let Some(ops)=data["operations"].as_object(){for (op,c) in ops{
        let _=writeln!(s,"{} | {} | {} | {} | {} | {} | {}",op,n(c,"worker_http"),n(c,"ws_sent"),n(c,"ws_received"),
            n(c,"turso_requests"),n(c,"turso_receipt_missing"),n(c,"http_error").saturating_add(n(c,"ws_error")).saturating_add(n(c,"firebird_error")));
    }}
    let fb=&data["firebird"];s.push_str("\r\n【Firebird 読み取り診断】\r\nP95は20件以上の上限値。未計測は「—」。\r\n");
    if fb["available"]!=true{s.push_str("未計測\r\n");return s}
    let state=&fb["state"];
    let _=writeln!(s,"接続モード：{} | 役割：{} | 接続状態：{} | 接続継続時間ms：{}",
        state["mode"].as_str().unwrap_or("—"),state["role"].as_str().unwrap_or("—"),state["connected"].as_bool().map(|v|if v{"接続中"}else{"切断"}).unwrap_or("—"),num(state,"uptime_ms"));
    for (k,label) in FB_COLUMNS{let _=writeln!(s,"{label}：{}",num(&fb["totals"],k));}
    s.push_str("\r\n【時間別 Firebird】\r\n");
    if let Some(hours)=fb["hours"].as_array(){for hour in hours.iter().rev(){
        let _=write!(s,"{}",hour["hour"].as_str().unwrap_or("—"));
        for (key,label) in FB_COLUMNS{let _=write!(s," | {label} {}",num(&hour["counts"],key));}s.push_str("\r\n");
    }}
    s
}
pub(crate) fn export(root:&Path,data:&Value)->Result<String,String>{
    let dir=root.join("data");fs::create_dir_all(&dir).map_err(|_|"保存先を作成できません。")?;
    let path=dir.join("traffic-export.csv");let mut s=format!("\u{feff}hour,{}\r\n",COLUMNS.join(","));
    if let Some(hours)=data["hours"].as_array(){for hour in hours{
        let _=write!(s,"{}",hour["hour"].as_str().unwrap_or("—"));
        for key in COLUMNS{let _=write!(s,",{}",n(&hour["counts"],key));}s.push_str("\r\n");
    }}
    fs::write(&path,s).map_err(|_|"CSV を保存できません。")?;
    Ok(format!("CSV保存：{}",path.display()))
}

#[cfg(test)] mod tests{
    use super::*;use serde_json::json;
    #[test]fn confirmed_and_unknown_counters_distinguished(){
        let data=json!({"totals":{"firebird_reads":2,"firebird_ms":414,"turso_requests":4,"turso_receipt_missing":3,"ws_received":21},"hours":[],"operations":{},"firebird":{"available":false}});
        let text=format(&data);
        assert!(text.contains("Firebird平均応答 ms：207"));assert!(text.contains("Turso HTTP試行（確認済み）：4"));assert!(text.contains("Turso通信数不明（操作数）：3"));
        assert!(text.contains("DO換算目安（請求値ではない）：2"));assert!(text.contains("未計測"));
    }
    #[test]fn firebird_telemetry_p95_and_cache_rate_preserve_unknown(){
        let data=json!({"totals":{},"firebird":{"available":true,"state":{"mode":"persistent","role":"active","connected":true,"uptime_ms":30000},"totals":{"sql":20,"sql_p95_bound_ms":250,"cache_hit_rate":0.5},"hours":[]}});
        let text=format(&data);
        assert!(text.contains("SQL：20"));assert!(text.contains("P95上限ms：250"));assert!(text.contains("キャッシュヒット率：50.0%"));assert!(text.contains("SQL失敗：—"));assert!(text.contains("役割：active"));
    }
    #[test]fn csv_bom_and_existing_columns(){
        let root=std::env::temp_dir().join(format!("mics-native-traffic-{}-{}",std::process::id(),chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()));
        let data=json!({"hours":[{"hour":"2026-12-23 00:00","counts":{"worker_http":10,"firebird_reads":2,"firebird_ms":400}}]});
        export(&root,&data).unwrap();let bytes=fs::read(root.join("data/traffic-export.csv")).unwrap();
        let s=String::from_utf8(bytes).unwrap();assert!(s.starts_with("\u{feff}hour,worker_http,ws_sent,ws_received,turso_requests,turso_receipt_missing,firebird_reads,avg_ms,github_http\r\n"));
        assert!(s.contains("2026-12-23 00:00,10,0,0,0,0,2,200,0"));
        fs::remove_dir_all(root).unwrap();
    }
}
