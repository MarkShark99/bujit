use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

fn main() {
    let addr = std::env::var("BUJIT_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let listener = TcpListener::bind(&addr).expect("failed to bind server address");
    println!("bujit-server listening on http://{addr}");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle_connection(stream),
            Err(err) => eprintln!("connection error: {err}"),
        }
    }
}

fn handle_connection(mut stream: TcpStream) {
    let mut buffer = [0u8; 1024];
    let Ok(bytes_read) = stream.read(&mut buffer) else {
        return;
    };
    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let request_line = request.lines().next().unwrap_or("");

    let (status, body) = if request_line.starts_with("GET /health")
        || request_line.starts_with("GET /api/health")
    {
        let core_status = budget_core::status_message();
        (
            "200 OK",
            format!(r#"{{"status":"ok","core":"{core_status}"}}"#),
        )
    } else {
        ("404 Not Found", r#"{"error":"not found"}"#.to_string())
    };

    let response = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: application/json\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         \r\n\
         {body}",
        body.len()
    );

    let _ = stream.write_all(response.as_bytes());
}
