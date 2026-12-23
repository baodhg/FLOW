use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use flow_local::bench;
use flow_local::runtime::{LlamaServer, LoopbackEndpoint};
use flow_local::workspace::{SourceFile, Workspace};
use serde_json::{Value, json};

fn serve(replies: Vec<(&'static str, Value)>) -> (LlamaServer, Receiver<(String, Value)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint: LoopbackEndpoint = listener.local_addr().unwrap().to_string().parse().unwrap();
    let (sender, receiver) = channel();
    thread::spawn(move || {
        for (status, reply) in replies {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let mut length = 0;
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).unwrap();
                if header.trim().is_empty() {
                    break;
                }
                if let Some(value) = header.to_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let path = request.split(' ').nth(1).unwrap().to_owned();
            sender
                .send((path, serde_json::from_slice(&body).unwrap()))
                .unwrap();
            let reply = reply.to_string();
            write!(
                reader.get_mut(),
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: {}\r\n\r\n{reply}",
                reply.len()
            )
            .unwrap();
        }
    });
    (LlamaServer::new(endpoint), receiver)
}

fn workspace() -> Workspace {
    Workspace {
        files: vec![SourceFile {
            path: "a.rs".to_owned(),
            lines: vec!["fn main() {}".to_owned()],
        }],
        ..Workspace::default()
    }
}

fn completion(prompt_n: usize, speed: f64) -> (&'static str, Value) {
    (
        "200 OK",
        json!({ "content": "x", "truncated": false, "timings": {
            "prompt_n": prompt_n, "prompt_ms": 100.0, "prompt_per_second": 40.0,
            "predicted_n": 2, "predicted_ms": 20.0, "predicted_per_second": speed,
        }}),
    )
}

#[test]
fn đo_đúng_độ_dài_prompt_yêu_cầu_và_lấy_trung_vị() {
    let tokens = ("200 OK", json!({ "tokens": [1, 2, 3, 4, 5, 6] }));
    let (server, requests) = serve(vec![
        tokens,
        completion(4, 10.0),
        completion(4, 90.0),
        completion(4, 30.0),
    ]);
    let report = bench::run(&server, &workspace(), 4, 2, 3).unwrap();
    assert_eq!(report.median_predicted_per_second, 30.0);
    assert_eq!(report.median_first_token_ms, 110.0);
    assert_eq!(requests.recv().unwrap().0, "/tokenize");
    let (path, body) = requests.recv().unwrap();
    assert_eq!(path, "/completion");
    assert_eq!(body["prompt"], json!([1, 2, 3, 4]));
    assert_eq!(body["cache_prompt"], json!(false));
}

#[test]
fn không_báo_số_đo_khi_prompt_bị_cắt() {
    let tokens = ("200 OK", json!({ "tokens": [1, 2, 3, 4] }));
    let (server, _requests) = serve(vec![tokens, completion(2, 10.0)]);
    let error = bench::run(&server, &workspace(), 4, 2, 1).unwrap_err();
    assert!(error.to_string().contains("2 of 4"), "{error}");
}

#[test]
fn chỉ_nhận_địa_chỉ_trên_máy_này() {
    for address in ["192.168.1.5:8080", "0.0.0.0:8080", "example.com:80"] {
        assert!(address.parse::<LoopbackEndpoint>().is_err(), "{address}");
    }
    assert!("127.0.0.1:8080".parse::<LoopbackEndpoint>().is_ok());
    assert!("[::1]:8080".parse::<LoopbackEndpoint>().is_ok());
}

#[test]
fn không_đi_theo_chuyển_hướng() {
    let (server, _requests) = serve(vec![("307 Temporary Redirect", json!({}))]);
    let error = server.tokenize("x").unwrap_err();
    assert!(error.to_string().contains("307"), "{error:#}");
}
