//! Yalnızca geliştirme için: arayüzü tarayıcıda Tauri olmadan çalıştırır.
//! POST /api/<komut> (JSON gövde) → gr_api::dispatch. Sadece 127.0.0.1.
//! Kullanım: cargo run -p gr-api --example devserver  (port 1421)

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

fn main() {
    let listener = TcpListener::bind("127.0.0.1:1421").expect("port 1421");
    eprintln!("gr-api devserver: http://127.0.0.1:1421");
    for stream in listener.incoming().flatten() {
        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            continue;
        }
        let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
        let mut len = 0usize;
        loop {
            let mut h = String::new();
            if reader.read_line(&mut h).is_err() || h == "\r\n" || h.is_empty() {
                break;
            }
            if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0u8; len];
        let _ = reader.read_exact(&mut body);
        let cmd = path.trim_start_matches("/api/");
        let input = serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
        let (status, out) = match gr_api::dispatch(cmd, input) {
            Ok(v) => ("200 OK", v.to_string()),
            Err(e) => ("400 Bad Request", serde_json::json!({ "error": e }).to_string()),
        };
        let mut s = &stream;
        let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
    }
}
