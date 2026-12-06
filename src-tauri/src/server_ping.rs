use serde::Serialize;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{timeout, Duration};

#[derive(Serialize)]
pub struct ServerStatus {
    pub online: bool,
    pub players_online: i64,
    pub players_max: i64,
    pub motd: String,
    pub latency_ms: u128,
}

fn write_varint(buf: &mut Vec<u8>, mut val: i32) {
    loop {
        if (val & !0x7F) == 0 {
            buf.push(val as u8);
            return;
        }
        buf.push(((val & 0x7F) | 0x80) as u8);
        val = ((val as u32) >> 7) as i32;
    }
}

async fn read_varint(stream: &mut TcpStream) -> Result<i32, String> {
    let mut num_read = 0;
    let mut result = 0i32;
    loop {
        let mut b = [0u8; 1];
        stream.read_exact(&mut b).await.map_err(|e| e.to_string())?;
        let val = (b[0] & 0x7F) as i32;
        result |= val << (7 * num_read);
        num_read += 1;
        if num_read > 5 {
            return Err("VarInt too big".into());
        }
        if (b[0] & 0x80) == 0 {
            break;
        }
    }
    Ok(result)
}

#[tauri::command]
pub async fn get_server_status(host: String, port: u16) -> Result<ServerStatus, String> {
    let addr = format!("{}:{}", host, port);
    let start = Instant::now();
    let mut stream = timeout(Duration::from_secs(4), TcpStream::connect(&addr))
        .await
        .map_err(|_| "Timeout".to_string())?
        .map_err(|e| e.to_string())?;

    // Handshake packet
    let mut handshake = Vec::new();
    write_varint(&mut handshake, 0x00);
    write_varint(&mut handshake, 767); // 1.21.1 protocol
    write_varint(&mut handshake, host.len() as i32);
    handshake.extend_from_slice(host.as_bytes());
    handshake.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake, 1); // Next state: status

    let mut packet = Vec::new();
    write_varint(&mut packet, handshake.len() as i32);
    packet.extend_from_slice(&handshake);
    // Status Request (len=1, id=0x00)
    packet.extend_from_slice(&[0x01, 0x00]);

    stream.write_all(&packet).await.map_err(|e| e.to_string())?;

    let _pkt_len = read_varint(&mut stream).await?;
    let _pkt_id = read_varint(&mut stream).await?;
    let json_len = read_varint(&mut stream).await? as usize;

    let mut json_buf = vec![0u8; json_len];
    stream.read_exact(&mut json_buf).await.map_err(|e| e.to_string())?;
    let latency_ms = start.elapsed().as_millis();

    let v: serde_json::Value = serde_json::from_slice(&json_buf).map_err(|e| e.to_string())?;
    let players_online = v["players"]["online"].as_i64().unwrap_or(0);
    let players_max = v["players"]["max"].as_i64().unwrap_or(0);
    let motd = v["description"]["text"]
        .as_str()
        .or_else(|| v["description"].as_str())
        .unwrap_or("")
        .to_string();

    Ok(ServerStatus {
        online: true,
        players_online,
        players_max,
        motd,
        latency_ms,
    })
}
