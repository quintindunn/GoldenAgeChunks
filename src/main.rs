use seedmap::{parse_seed, A104TerrainGenerator, FeatureLayer};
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
            Ok(mut stream) => {
                if let Err(error) = handle_connection(&mut stream) {
                    eprintln!("request failed: {error}");
                }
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
        let parameters = query_parameters(query);
        let seed = parse_seed(parameters.get("seed").map(String::as_str).unwrap_or("0"));
        let center_x = parameters
            .get("x")
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(0);
        let center_z = parameters
            .get("z")
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(0);
        let radius = parameters
            .get("radius")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(4)
            .clamp(1, 16);
        let snow_covered = snow_parameter(&parameters);
        let layers = requested_feature_layers(&parameters, true);
        let diameter = radius * 2;
        let mut generator = A104TerrainGenerator::with_snow_covered(seed, snow_covered);
        let features = generator.query_features(
            center_x - radius as i32,
            center_z - radius as i32,
            diameter,
            diameter,
            &layers,
        );
        return write_response(
            stream,
            "application/json; charset=utf-8",
            &features.to_json(),
        );
    }

    if let Some(query) = path.strip_prefix("/map?") {
        let parameters = query_parameters(query);
        let seed = parse_seed(parameters.get("seed").map(String::as_str).unwrap_or("0"));
        let center_x = parameters
            .get("x")
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(0);
        let center_z = parameters
            .get("z")
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(0);
        let radius = parameters
            .get("radius")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(4)
            .clamp(1, 16);
        let snow_covered = snow_parameter(&parameters);
        let diameter = radius * 2;
        let layers = requested_feature_layers(&parameters, false);
        let mut generator = A104TerrainGenerator::with_snow_covered(seed, snow_covered);
        let (region, features) = generator.generate_populated_region_with_features(
            center_x - radius as i32,
            center_z - radius as i32,
            diameter,
            diameter,
            &layers,
        );
        return write_response(
            stream,
            "application/json; charset=utf-8",
            &region.to_json_with_features(&features),
        );
    }

    write_response(stream, "text/html; charset=utf-8", INDEX_HTML)
}

fn snow_parameter(parameters: &std::collections::HashMap<String, String>) -> bool {
    matches!(
        parameters.get("snow").map(String::as_str),
        Some("1") | Some("true")
    )
}

fn requested_feature_layers(
    parameters: &std::collections::HashMap<String, String>,
    default_all: bool,
) -> Vec<FeatureLayer> {
    match parameters.get("layers") {
        Some(value) => value.split(',').filter_map(FeatureLayer::parse).collect(),
        None if default_all => FeatureLayer::ALL.to_vec(),
        None => Vec::new(),
    }
}

fn query_parameters(query: &str) -> std::collections::HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            Some((key.to_string(), percent_decode(value)))
        })
        .collect()
}

fn percent_decode(value: &str) -> String {
    let mut decoded = String::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = hex_value(bytes[index + 1]);
            let low = hex_value(bytes[index + 2]);
            if let (Some(high), Some(low)) = (high, low) {
                decoded.push((high * 16 + low) as char);
                index += 3;
                continue;
            }
        }
        decoded.push(if bytes[index] == b'+' {
            ' '
        } else {
            bytes[index] as char
        });
        index += 1;
    }
    decoded
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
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
