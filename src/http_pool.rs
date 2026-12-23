//! Process-owned HTTP/1.1 agents. Keep TLS validation and the existing
//! independent 15s coordinator / 8s alias timeout policies.
use std::{sync::OnceLock, time::Duration};

static COORDINATOR: OnceLock<ureq::Agent> = OnceLock::new();
static ALIASES: OnceLock<ureq::Agent> = OnceLock::new();

fn new_agent(timeout: Duration) -> ureq::Agent {
    // ureq's default rustls configuration validates certificates and hostnames.
    // Clones share the same underlying connection pool. No retries are added.
    ureq::AgentBuilder::new().timeout(timeout).build()
}
pub(crate) fn coordinator() -> ureq::Agent {
    COORDINATOR.get_or_init(|| new_agent(Duration::from_secs(15))).clone()
}
pub(crate) fn aliases() -> ureq::Agent {
    ALIASES.get_or_init(|| new_agent(Duration::from_secs(8))).clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        thread,
        time::Instant,
    };

    // Explicit loopback only; never use a factory host, Worker, or database.
    fn run_http_fixture(mut agent: impl FnMut() -> ureq::Agent, close: bool) -> (usize, usize) {
        const N: usize = 6;
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(25);
            let mut accepts = 0;
            let mut requests = 0;
            while requests < N {
                assert!(Instant::now() < deadline, "HTTP fixture timed out");
                let (socket, _) = match listener.accept() {
                    Ok(pair) => pair,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    Err(e) => panic!("accept failed: {e}"),
                };
                accepts += 1;
                // On Winsock, accept inherits the nonblocking listener mode.
                // A keep-alive request must not be mistaken for a closed socket.
                socket.set_nonblocking(false).unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                socket.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut stream = BufReader::new(socket);
                loop {
                    let mut first = String::new();
                    match stream.read_line(&mut first) {
                        Ok(0) => break, // a fresh agent closed its previous socket
                        Ok(_) => {}
                        Err(e) => panic!("HTTP fixture read: {e}"),
                    }
                    let mut content_length = 0usize;
                    loop {
                        let mut header = String::new();
                        assert!(stream.read_line(&mut header).unwrap() > 0);
                        if header == "\r\n" { break; }
                        if let Some(v) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                            content_length = v.trim().parse().unwrap();
                        }
                    }
                    assert!(content_length < 256);
                    let mut body = vec![0; content_length];
                    stream.read_exact(&mut body).unwrap();
                    // Both reads and acknowledged writes must preserve payload
                    // and request count. The test is intentionally not a throughput test.
                    if requests % 2 == 0 {
                        assert_eq!(first, "GET /probe HTTP/1.1\r\n");
                        assert!(body.is_empty());
                    } else {
                        assert_eq!(first, "POST /probe HTTP/1.1\r\n");
                        assert_eq!(serde_json::from_slice::<serde_json::Value>(&body).unwrap()["sequence"], serde_json::json!(requests));
                    }
                    requests += 1;
                    let reply = format!("{{\"ack\":{requests}}}");
                    let connection = if close { "close" } else { "keep-alive" };
                    write!(stream.get_mut(),
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {connection}\r\n\r\n{reply}",
                        reply.len()).unwrap();
                    stream.get_mut().flush().unwrap();
                    if close || requests == N { break; }
                }
            }
            (accepts, requests)
        });
        for i in 0..N {
            let url = format!("{endpoint}/probe");
            let a = agent();
            let response = if i % 2 == 0 {
                a.get(&url).call()
            } else {
                a.post(&url).send_json(serde_json::json!({"sequence":i}))
            }.unwrap();
            assert_eq!(response.into_json::<serde_json::Value>().unwrap()["ack"], serde_json::json!(i+1));
        }
        worker.join().unwrap()
    }

    #[test]
    fn pooled_http_reuses_tcp_without_altering_requests_or_acknowledgements() {
        let fresh = run_http_fixture(||new_agent(Duration::from_secs(15)), false);
        let pooled = run_http_fixture(coordinator, false);
        let alias_pool = run_http_fixture(aliases, false);
        assert_eq!(fresh, (6,6));
        assert_eq!(pooled, (1,6));
        assert_eq!(alias_pool, (1,6));
        println!("HTTP mock fresh_tcp={} pooled_tcp={} identical_http={}",fresh.0,pooled.0,pooled.1);
    }

    #[test]
    fn a_server_closing_sockets_remains_supported() {
        let closed = run_http_fixture(coordinator, true);
        assert_eq!(closed, (6,6));
    }
    #[test]
    fn lost_post_ack_on_a_reused_connection_is_not_immediately_replayed() {
        let listener=TcpListener::bind(("127.0.0.1",0)).unwrap();
        let endpoint=format!("http://{}",listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let worker=thread::spawn(move || {
            let deadline=Instant::now()+Duration::from_secs(10);
            let (socket,_)=loop {
                match listener.accept(){
                    Ok(x)=>break x,
                    Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>{
                        assert!(Instant::now()<deadline,"no fixture connection");
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(e)=>panic!("accept failed: {e}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            socket.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut stream=BufReader::new(socket);
            // Warm and return the TCP connection to the agent pool.
            let mut line=String::new();
            assert!(stream.read_line(&mut line).unwrap()>0);
            assert_eq!(line,"GET /warm HTTP/1.1\r\n");
            loop { line.clear();assert!(stream.read_line(&mut line).unwrap()>0);if line=="\r\n"{break} }
            stream.get_mut().write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: keep-alive\r\n\r\n{}").unwrap();
            stream.get_mut().flush().unwrap();
            line.clear();
            assert!(stream.read_line(&mut line).unwrap()>0);
            assert_eq!(line,"POST /write HTTP/1.1\r\n");
            let mut length=0usize;
            loop{
                line.clear();assert!(stream.read_line(&mut line).unwrap()>0);
                if line=="\r\n"{break}
                if let Some(v)=line.to_ascii_lowercase().strip_prefix("content-length:"){length=v.trim().parse().unwrap();}
            }
            assert!(length<256);
            let mut payload=vec![0;length];stream.read_exact(&mut payload).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&payload).unwrap(),serde_json::json!({"probe":1}));
            // Server has received the write. Close without an ACK. Any
            // immediate redial in this call would replay an uncertain write.
            drop(stream);
            let until=Instant::now()+Duration::from_millis(750);
            while Instant::now()<until{
                match listener.accept(){
                    Ok((_replayed,_))=>return false,
                    Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>thread::sleep(Duration::from_millis(5)),
                    Err(e)=>panic!("accept failed: {e}"),
                }
            }
            true
        });
        coordinator().get(&format!("{endpoint}/warm")).call().unwrap().into_json::<serde_json::Value>().unwrap();
        let reply=coordinator().post(&format!("{endpoint}/write")).send_json(serde_json::json!({"probe":1}));
        assert!(reply.is_err(),"an unacknowledged write must be an error");
        assert!(worker.join().unwrap(),"unexpected immediate redial after unacknowledged write");
    }

}
