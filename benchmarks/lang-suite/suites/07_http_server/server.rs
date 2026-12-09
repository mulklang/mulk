use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

const RESP: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 27\r\nConnection: keep-alive\r\n\r\n{\"message\":\"Hello, World!\"}";

fn handle_client(mut stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let mut buf = [0u8; 4096];
    let mut fill = 0usize;
    loop {
        match stream.read(&mut buf[fill..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                fill += n;
                while let Some(pos) = buf[..fill].windows(4).position(|w| w == b"\r\n\r\n") {
                    if stream.write_all(RESP).is_err() {
                        return;
                    }
                    let consumed = pos + 4;
                    buf.copy_within(consumed..fill, 0);
                    fill -= consumed;
                }
            }
        }
    }
}

fn main() {
    let port = env::var("PORT").unwrap_or_else(|_| "8080".into());
    let listener = Arc::new(Mutex::new(
        TcpListener::bind(format!("127.0.0.1:{port}")).unwrap(),
    ));
    let mut workers = Vec::new();
    for _ in 0..8 {
        let l = listener.clone();
        workers.push(thread::spawn(move || loop {
            let stream = {
                let guard = l.lock().unwrap();
                guard.accept()
            };
            if let Ok((s, _)) = stream {
                thread::spawn(move || handle_client(s));
            }
        }));
    }
    for w in workers {
        let _ = w.join();
    }
}
