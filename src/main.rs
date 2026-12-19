use seedmap::web_api::{render_features_query, render_map_query};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

const INDEX_HTML: &str = include_str!("../web/index.html");

fn main() -> std::io::Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "7878".to_string());
    let address = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&address)?;
    println!("Minecraft Seed Map running at http://{address}");
    println!("a1.0.4 terrain and population rendering");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                std::thread::spawn(move || {
                    let mut stream = stream;
                    if let Err(error) = handle_connection(&mut stream) {
                        eprintln!("request failed: {error}");
                    }
                });
            }
            Err(error) => eprintln!("connection failed: {error}"),
        }
    }
    Ok(())
}

fn handle_connection(stream: &mut TcpStream) -> std::io::Result<()> {
    let mut buffer = [0u8; 8192];
    let bytes_read = stream.read(&mut buffer)?;
    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let request_line = request.lines().next().unwrap_or_default();
    let path = request_line.split_whitespace().nth(1).unwrap_or("/");

    if let Some(query) = path.strip_prefix("/features?") {
        return write_response(
            stream,
            "application/json; charset=utf-8",
            &render_features_query(query),
        );
    }

    if let Some(query) = path.strip_prefix("/map?") {
        return write_response(
            stream,
            "application/json; charset=utf-8",
            &render_map_query(query),
        );
    }

    write_response(stream, "text/html; charset=utf-8", INDEX_HTML)
}

fn write_response(stream: &mut TcpStream, content_type: &str, body: &str) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}
