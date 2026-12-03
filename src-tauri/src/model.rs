use serde::{Deserialize, Serialize};
use std::net::SocketAddrV4;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub const MAX_TEXT_BYTES: usize = 64 * 1024;
pub const MAX_FILE_BYTES: u64 = 1024 * 1024 * 1024;
pub const PAGE_SIZE: usize = 80;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: Uuid,
    pub name: String,
    pub platform: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Hello {
    pub device: Device,
    pub port: u16,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Payload {
    Probe,
    Text { id: Uuid, text: String },
    File { id: Uuid, name: String, size: u64 },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub seq: i64,
    pub id: Uuid,
    pub outgoing: bool,
    pub sent_at: i64,
    pub text: Option<String>,
    pub file_name: Option<String>,
    pub file_size: Option<u64>,
    #[serde(skip)]
    pub file_key: Option<String>,
}

impl Message {
    pub fn new(payload: Payload, outgoing: bool, file_key: Option<String>) -> Self {
        let (id, text, file_name, file_size) = match payload {
            Payload::Text { id, text } => (id, Some(text), None, None),
            Payload::File { id, name, size } => (id, None, Some(name), Some(size)),
            Payload::Probe => unreachable!("probes are never stored as messages"),
        };
        Self {
            seq: 0,
            id,
            outgoing,
            sent_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64,
            text,
            file_name,
            file_size,
            file_key,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    #[serde(flatten)]
    pub device: Device,
    pub last_seq: i64,
    pub last_at: Option<i64>,
    pub last_preview: Option<String>,
    pub unread: u32,
    pub address: Option<SocketAddrV4>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub revision: u64,
    pub device: Device,
    pub addresses: Vec<SocketAddrV4>,
    pub discovery_status: Option<String>,
    pub contacts: Vec<Contact>,
}

pub fn display_name(name: &str, max_chars: usize) -> String {
    name.chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn file_name(name: &str) -> String {
    let clean = display_name(
        &name
            .chars()
            .map(|character| match character {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                _ => character,
            })
            .collect::<String>(),
        160,
    );
    if clean.trim_matches(['.', ' ']).is_empty() {
        "附件".into()
    } else {
        clean.trim_end_matches('.').to_owned()
    }
}
