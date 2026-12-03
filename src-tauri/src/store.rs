use crate::model::{Contact, Device, Message, PAGE_SIZE};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub struct Store {
    connection: Mutex<Connection>,
    pub attachments: PathBuf,
    _profile_lock: File,
}

impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        let attachments = root.join("attachments");
        fs::create_dir_all(&attachments)?;
        let profile_lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("profile.lock"))?;
        profile_lock.try_lock().map_err(|error| {
            std::io::Error::other(format!("聊天记录无法锁定，请检查邻讯是否正在运行：{error}"))
        })?;
        let connection = Connection::open(root.join("chat.sqlite3"))?;
        connection.busy_timeout(Duration::from_secs(4))?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS peers (
               id BLOB PRIMARY KEY, name TEXT NOT NULL, platform TEXT NOT NULL,
               read_through INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS messages (
               seq INTEGER PRIMARY KEY,
               peer_id BLOB NOT NULL REFERENCES peers(id),
               id BLOB NOT NULL, outgoing INTEGER NOT NULL, sent_at INTEGER NOT NULL,
               text TEXT, file_name TEXT, file_size INTEGER, file_key TEXT,
               UNIQUE (peer_id, id, outgoing)
             );
             CREATE INDEX IF NOT EXISTS chat_order ON messages(peer_id, seq);
             CREATE TABLE IF NOT EXISTS manual_hosts (address TEXT PRIMARY KEY);",
        )?;
        let store = Self {
            connection: Mutex::new(connection),
            attachments,
            _profile_lock: profile_lock,
        };
        store.cleanup_attachments()?;
        Ok(store)
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection.lock().expect("database lock")
    }

    fn cleanup_attachments(&self) -> Result<()> {
        let connection = self.connection();
        let mut statement =
            connection.prepare("SELECT file_key FROM messages WHERE file_key IS NOT NULL")?;
        let referenced = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<std::collections::HashSet<_>>>()?;
        for entry in fs::read_dir(&self.attachments)?.flatten() {
            let name = entry.file_name();
            if let Some(name) = name.to_str() {
                if (name.starts_with(".transfer-") || Uuid::parse_str(name).is_ok())
                    && !referenced.contains(name)
                {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        Ok(())
    }

    pub fn id(&self) -> Result<Uuid> {
        let connection = self.connection();
        connection.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES ('id', ?1)",
            [Uuid::new_v4().to_string()],
        )?;
        let saved: String =
            connection.query_row("SELECT value FROM settings WHERE key='id'", [], |row| {
                row.get(0)
            })?;
        Ok(Uuid::parse_str(&saved)?)
    }

    pub fn save_peer(&self, peer: &Device) -> Result<()> {
        self.connection().execute(
            "INSERT INTO peers (id, name, platform) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, platform=excluded.platform
             WHERE peers.name != excluded.name OR peers.platform != excluded.platform",
            params![peer.id.as_bytes().as_slice(), peer.name, peer.platform],
        )?;
        Ok(())
    }

    pub fn contacts(&self) -> Result<Vec<Contact>> {
        let connection = self.connection();
        let mut statement = connection.prepare(
            "SELECT p.id, p.name, p.platform, COALESCE(m.seq, 0), m.sent_at,
                    COALESCE(substr(m.text, 1, 100), m.file_name),
                    (SELECT count(*) FROM messages n
                      WHERE n.peer_id=p.id AND n.seq>p.read_through AND NOT n.outgoing)
             FROM peers p
             LEFT JOIN messages m ON m.seq=(SELECT max(seq) FROM messages WHERE peer_id=p.id)
             ORDER BY m.seq DESC, p.name COLLATE NOCASE, p.id",
        )?;
        let contacts = statement
            .query_map([], |row| {
                Ok(Contact {
                    device: Device {
                        id: uuid_column(row, 0)?,
                        name: row.get(1)?,
                        platform: row.get(2)?,
                    },
                    last_seq: row.get(3)?,
                    last_at: row.get(4)?,
                    last_preview: row.get(5)?,
                    unread: row.get(6)?,
                    address: None,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(contacts)
    }

    pub fn message_exists(&self, peer: Uuid, id: Uuid, outgoing: bool) -> Result<bool> {
        Ok(self.connection().query_row(
            "SELECT EXISTS(SELECT 1 FROM messages WHERE peer_id=?1 AND id=?2 AND outgoing=?3)",
            params![
                peer.as_bytes().as_slice(),
                id.as_bytes().as_slice(),
                outgoing
            ],
            |row| row.get(0),
        )?)
    }

    pub fn insert(&self, peer: Uuid, message: &Message) -> Result<bool> {
        let changed = self.connection().execute(
            "INSERT INTO messages (peer_id, id, outgoing, sent_at, text, file_name, file_size, file_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT(peer_id,id,outgoing) DO NOTHING",
            params![
                peer.as_bytes().as_slice(), message.id.as_bytes().as_slice(), message.outgoing,
                message.sent_at, message.text, message.file_name, message.file_size.map(|size| size as i64), message.file_key
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn history(
        &self,
        peer: Uuid,
        before: Option<i64>,
        after: Option<i64>,
    ) -> Result<Vec<Message>> {
        let connection = self.connection();
        let mut statement = connection.prepare(if after.is_some() {
            "SELECT seq,id,outgoing,sent_at,text,file_name,file_size,file_key
             FROM messages WHERE peer_id=?1 AND seq>?2 ORDER BY seq LIMIT ?3"
        } else {
            "SELECT seq,id,outgoing,sent_at,text,file_name,file_size,file_key
             FROM messages WHERE peer_id=?1 AND seq<?2 ORDER BY seq DESC LIMIT ?3"
        })?;
        let mut messages = statement
            .query_map(
                params![
                    peer.as_bytes().as_slice(),
                    after.or(before).unwrap_or(i64::MAX),
                    PAGE_SIZE as i64
                ],
                read_message,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if after.is_none() {
            messages.reverse();
        }
        Ok(messages)
    }

    pub fn transcript(&self, peer: Uuid, own_name: &str) -> Result<String> {
        let connection = self.connection();
        let peer_name: String = connection.query_row(
            "SELECT name FROM peers WHERE id=?1",
            [peer.as_bytes().as_slice()],
            |row| row.get(0),
        )?;
        let mut statement = connection.prepare(
            "SELECT seq,id,outgoing,sent_at,text,file_name,file_size,file_key
             FROM messages WHERE peer_id=?1 ORDER BY seq",
        )?;
        let mut transcript = String::new();
        for result in statement.query_map([peer.as_bytes().as_slice()], read_message)? {
            let message = result?;
            if !transcript.is_empty() {
                transcript.push_str("\n\n");
            }
            let date = chrono::DateTime::from_timestamp_millis(message.sent_at)
                .unwrap_or_default()
                .with_timezone(&chrono::Local);
            let author = if message.outgoing {
                own_name
            } else {
                &peer_name
            };
            use std::fmt::Write;
            writeln!(transcript, "{}  {}", date.format("%Y-%m-%d %H:%M"), author)?;
            if let Some(text) = message.text {
                transcript.push_str(&text);
            }
            if let Some(name) = message.file_name {
                write!(transcript, "[附件] {name}")?;
            }
        }
        Ok(transcript)
    }

    pub fn mark_read(&self, peer: Uuid, through: i64) -> Result<bool> {
        Ok(self.connection().execute(
            "UPDATE peers SET read_through=?2 WHERE id=?1 AND read_through<?2",
            params![peer.as_bytes().as_slice(), through],
        )? > 0)
    }

    pub fn attachment(&self, seq: i64) -> Result<(PathBuf, String)> {
        let entry = self
            .connection()
            .query_row(
                "SELECT file_key, file_name FROM messages WHERE seq=?1 AND file_key IS NOT NULL",
                [seq],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        let (key, name) = entry.ok_or("附件记录不存在")?;
        let key = Uuid::parse_str(&key)?;
        Ok((self.attachments.join(key.to_string()), name))
    }

    pub fn manual_hosts(&self) -> Result<Vec<std::net::SocketAddrV4>> {
        let connection = self.connection();
        let mut statement = connection.prepare("SELECT address FROM manual_hosts")?;
        let hosts = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .filter_map(|row| row.ok()?.parse().ok())
            .collect();
        Ok(hosts)
    }

    pub fn remember_host(&self, address: std::net::SocketAddrV4) -> Result<()> {
        self.connection().execute(
            "INSERT OR IGNORE INTO manual_hosts (address) VALUES (?1)",
            [address.to_string()],
        )?;
        Ok(())
    }
}

fn uuid_column(row: &Row<'_>, index: usize) -> rusqlite::Result<Uuid> {
    let blob = row.get_ref(index)?.as_blob()?;
    Uuid::from_slice(blob).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Blob,
            Box::new(error),
        )
    })
}

fn read_message(row: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        seq: row.get(0)?,
        id: uuid_column(row, 1)?,
        outgoing: row.get(2)?,
        sent_at: row.get(3)?,
        text: row.get(4)?,
        file_name: row.get(5)?,
        file_size: row
            .get::<_, Option<i64>>(6)?
            .and_then(|number| u64::try_from(number).ok()),
        file_key: row.get(7)?,
    })
}
