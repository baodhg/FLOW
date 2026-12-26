use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use serde_json::Value;

fn read_request(stream: &TcpStream) -> Vec<u8> {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    body
}

pub fn respond_with(
    status: &'static str,
    mut reply: impl FnMut(&[u8]) -> String + Send + 'static,
) -> String {
    respond_each(move |body| (status, reply(body)))
}

pub fn respond_each(
    mut reply: impl FnMut(&[u8]) -> (&'static str, String) + Send + 'static,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let request = read_request(&stream);
            let (status, body) = if let Ok(data) = serde_json::from_slice::<Value>(&request)
                && data.get("add_special").is_some()
            {
                let count = if data["content"] == "overflow-test" {
                    34001
                } else if data["content"] == "too-long" {
                    257
                } else {
                    1
                };
                let tokens = serde_json::json!({"tokens":vec![1;count]});
                ("200 OK", tokens.to_string())
            } else {
                reply(&request)
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    address
}

pub fn chat_body(answer: &Value) -> String {
    let body = serde_json::json!({
        "model_path": "/models/tiny.gguf", "build_info": "b1",
        "choices": [{ "finish_reason": "stop", "message": { "content": answer.to_string(),"reasoning_content":"private-thought" } }],
        "timings": { "cache_n": 0, "prompt_n": 9, "prompt_ms": 5.0, "prompt_per_second": 1.0,
            "predicted_n": 3, "predicted_ms": 5.0, "predicted_per_second": 1.0 }
    });
    body.to_string()
}
