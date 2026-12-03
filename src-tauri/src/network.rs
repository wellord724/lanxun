use crate::model::{
    display_name, file_name, Device, Hello, Message, Overview, Payload, MAX_AVATAR_BYTES,
    MAX_FILE_BYTES, MAX_TEXT_BYTES,
};
use crate::store::{Result, Store};
use if_addrs::{get_if_addrs, IfAddr, Ifv4Addr};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::{Builder, NamedTempFile};
use uuid::Uuid;

pub const DISCOVERY_PORT: u16 = 42763;
pub const CHAT_PORT: u16 = 42764;
const PRESENCE_TTL: Duration = Duration::from_secs(14);
const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(3);
const PROBE_INTERVAL: Duration = Duration::from_secs(7);
const MAX_CONNECTIONS: usize = 16;
const MAX_CONTACTS: usize = 512;
const IO_TIMEOUT: Duration = Duration::from_secs(12);
const MAGIC: [u8; 8] = *b"LANXUN01";

#[derive(Deserialize, Serialize)]
struct Announcement {
    service: String,
    hello: Hello,
}

#[derive(Deserialize, Serialize)]
struct Request {
    from: Hello,
    to: Option<Uuid>,
    payload: Payload,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Reply {
    Here { hello: Hello },
    Avatar { size: usize },
    Ready,
    Stored,
    Error { message: String },
}

struct LivePeer {
    device: Device,
    endpoints: Vec<(SocketAddrV4, Instant)>,
}

pub struct Core {
    pub store: Store,
    local: Hello,
    own_avatar: Mutex<Option<Uuid>>,
    unread_listener: Mutex<Option<SyncSender<()>>>,
    live: Mutex<HashMap<Uuid, LivePeer>>,
    networks: Mutex<Vec<Ifv4Addr>>,
    revision: AtomicU64,
    announce_requested: AtomicBool,
    discovery_status: Mutex<Option<String>>,
    tasks: AtomicUsize,
}

impl Core {
    pub fn start(
        root: &Path,
        name: String,
        device_name: Option<String>,
        port: u16,
        discovery_port: u16,
    ) -> Result<Arc<Self>> {
        let store = Store::open(root)?;
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).or_else(|error| {
            if error.kind() != io::ErrorKind::AddrInUse {
                return Err(error);
            }
            TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))
        })?;
        let local = Hello {
            device: Device {
                id: store.id()?,
                name,
                platform: std::env::consts::OS.to_owned(),
                device_name,
                avatar_id: None,
            },
            port: listener.local_addr()?.port(),
        };
        let core = Arc::new(Self {
            own_avatar: Mutex::new(store.avatar_id(local.device.id)?),
            unread_listener: Mutex::new(None),
            local,
            store,
            live: Mutex::new(HashMap::new()),
            networks: Mutex::new(networks()),
            revision: AtomicU64::new(1),
            announce_requested: AtomicBool::new(false),
            discovery_status: Mutex::new(None),
            tasks: AtomicUsize::new(0),
        });
        let weak = Arc::downgrade(&core);
        thread::Builder::new()
            .name("lanxun-inbound".into())
            .spawn(move || accept_connections(weak, listener))?;
        let weak = Arc::downgrade(&core);
        thread::Builder::new()
            .name("lanxun-discovery".into())
            .spawn(move || discover(weak, discovery_port))?;
        Ok(core)
    }

    pub fn changed(&self) {
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub fn name(&self) -> &str {
        self.local.device.display_id()
    }

    fn hello(&self) -> Hello {
        let mut hello = self.local.clone();
        hello.device.avatar_id = *self.own_avatar.lock().expect("local avatar lock");
        hello
    }

    pub fn subscribe_unread(&self) -> Receiver<()> {
        let (sender, receiver) = mpsc::sync_channel(1);
        let _ = sender.try_send(());
        *self.unread_listener.lock().expect("unread listener lock") = Some(sender);
        receiver
    }

    fn unread_changed(&self) {
        if let Some(listener) = self
            .unread_listener
            .lock()
            .expect("unread listener lock")
            .as_ref()
        {
            let _ = listener.try_send(());
        }
    }

    pub fn mark_read(&self, peer: Uuid, through: i64) -> Result<()> {
        if self.store.mark_read(peer, through)? {
            self.changed();
            self.unread_changed();
        }
        Ok(())
    }

    pub fn set_remark(&self, peer: Uuid, remark: &str) -> Result<()> {
        if self.store.set_remark(peer, &display_name(remark, 64))? {
            self.changed();
        }
        Ok(())
    }

    pub fn set_avatar(&self, png: Option<Vec<u8>>) -> Result<()> {
        let mut avatar = self.own_avatar.lock().expect("local avatar lock");
        let new_image = png.as_deref().map(|png| (Uuid::new_v4(), png));
        self.store.set_own_avatar(self.local.device.id, new_image)?;
        *avatar = new_image.map(|(id, _)| id);
        drop(avatar);
        self.changed();
        self.refresh();
        Ok(())
    }

    pub fn avatar(&self, peer: Uuid, version: Uuid) -> Result<Option<Vec<u8>>> {
        let cached = self.store.avatar(peer, version)?;
        if cached.is_some() || peer == self.local.device.id {
            return Ok(cached);
        }
        let request = Request {
            from: self.hello(),
            to: Some(peer),
            payload: Payload::Avatar { version },
        };
        let timeout = Duration::from_millis(1400);
        for address in self.endpoints(peer) {
            let Ok(mut stream) = connect(address, timeout) else {
                continue;
            };
            stream.set_read_timeout(Some(timeout))?;
            let Ok(Reply::Avatar { size }) =
                send_request(&mut stream, &request).and_then(|_| read_frame(&mut stream, 4096))
            else {
                continue;
            };
            if size == 0 || size > MAX_AVATAR_BYTES {
                continue;
            }
            let mut png = vec![0; size];
            if stream.read_exact(&mut png).is_ok() {
                let png = crate::avatar::from_peer(&png)?;
                self.store.cache_avatar(peer, version, &png)?;
                return Ok(Some(png));
            }
        }
        Ok(None)
    }

    pub fn refresh(&self) {
        self.announce_requested.store(true, Ordering::Release);
    }

    pub fn overview(&self, known_revision: Option<u64>) -> Result<Option<Overview>> {
        let revision = self.revision.load(Ordering::Acquire);
        if known_revision == Some(revision) {
            return Ok(None);
        }
        let discovery_status = self
            .discovery_status
            .lock()
            .expect("discovery status lock")
            .clone();
        let addresses = self
            .networks
            .lock()
            .expect("interface lock")
            .iter()
            .filter(|network| {
                !network.ip.is_loopback()
                    && (network.broadcast.is_some() || !network.ip.is_link_local())
            })
            .map(|network| SocketAddrV4::new(network.ip, self.local.port))
            .collect();
        let mut contacts = self.store.contacts()?;
        let live = self.live.lock().expect("peer lock");
        for contact in &mut contacts {
            contact.address = live
                .get(&contact.device.id)
                .and_then(|peer| peer.endpoints.first())
                .map(|(address, _)| *address);
        }
        contacts.retain(|contact| {
            contact.address.is_some() || contact.last_seq > 0 || !contact.remark.is_empty()
        });
        Ok(Some(Overview {
            revision,
            device: self.hello().device,
            addresses,
            discovery_status,
            contacts,
        }))
    }

    fn local_address(&self, address: Ipv4Addr) -> bool {
        !address.is_unspecified()
            && !address.is_multicast()
            && !address.is_broadcast()
            && (address.is_loopback()
                || self
                    .networks
                    .lock()
                    .expect("interface lock")
                    .iter()
                    .any(|network| {
                        let mask = u32::from(network.netmask);
                        mask != 0
                            && Some(address) != network.broadcast
                            && (u32::from(network.ip) & mask) == (u32::from(address) & mask)
                    }))
    }

    fn record(&self, mut hello: Hello, ip: Ipv4Addr) -> Result<()> {
        if hello.device.id == self.local.device.id || hello.device.id.is_nil() || hello.port == 0 {
            return Err("目标地址指向本机，或对方身份无效".into());
        }
        hello.device.name = display_name(&hello.device.name, 80);
        if hello.device.name.is_empty() {
            return Err("对方用户名为空".into());
        }
        hello.device.device_name = hello
            .device
            .device_name
            .as_deref()
            .map(|name| display_name(name, 80))
            .filter(|name| !name.is_empty());
        hello.device.avatar_id = hello.device.avatar_id.filter(|id| !id.is_nil());
        hello.device.platform = match hello.device.platform.as_str() {
            "linux" | "macos" | "windows" => hello.device.platform,
            _ => "other".into(),
        };
        let address = SocketAddrV4::new(ip, hello.port);
        let mut live = self.live.lock().expect("peer lock");
        if !live.contains_key(&hello.device.id) && live.len() >= MAX_CONTACTS {
            return Err("当前在线联系人已达上限".into());
        }
        if live
            .get(&hello.device.id)
            .is_none_or(|peer| peer.device != hello.device)
        {
            self.store.save_peer(&hello.device)?;
        }
        let peer = live.entry(hello.device.id).or_insert_with(|| LivePeer {
            device: hello.device.clone(),
            endpoints: Vec::new(),
        });
        let mut changed = peer.device != hello.device;
        peer.device = hello.device;
        let now = Instant::now();
        if let Some((_, last_seen)) = peer
            .endpoints
            .iter_mut()
            .find(|(endpoint, _)| *endpoint == address)
        {
            *last_seen = now;
        } else {
            let position = peer
                .endpoints
                .iter()
                .position(|(endpoint, _)| endpoint.ip() == &ip)
                .unwrap_or(peer.endpoints.len());
            if position < peer.endpoints.len() {
                peer.endpoints[position] = (address, now);
            } else if peer.endpoints.len() < 8 {
                peer.endpoints.push((address, now));
            }
            changed = true;
        }
        if changed {
            self.changed();
        }
        Ok(())
    }

    fn expire(&self) {
        let mut live = self.live.lock().expect("peer lock");
        let mut changed = false;
        live.retain(|_, peer| {
            let count = peer.endpoints.len();
            peer.endpoints
                .retain(|(_, seen)| seen.elapsed() < PRESENCE_TTL);
            changed |= peer.endpoints.len() != count;
            !peer.endpoints.is_empty()
        });
        if changed {
            self.changed();
        }
    }

    pub fn connect_address(&self, input: &str) -> Result<()> {
        let address: SocketAddrV4 = input
            .trim()
            .parse::<Ipv4Addr>()
            .map(|ip| SocketAddrV4::new(ip, CHAT_PORT))
            .or_else(|_| input.trim().parse())
            .map_err(|_| "请输入局域网 IPv4 地址，可附加端口")?;
        self.probe(address, Duration::from_secs(2))
            .map_err(|error| format!("连接失败：{error}"))?;
        self.store.remember_host(address)?;
        Ok(())
    }

    fn probe(&self, address: SocketAddrV4, timeout: Duration) -> Result<()> {
        if address.port() == 0 || !self.local_address(*address.ip()) {
            return Err("该地址不在本机连接的局域网内".into());
        }
        let mut stream = connect(address, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        send_request(
            &mut stream,
            &Request {
                from: self.hello(),
                to: None,
                payload: Payload::Probe,
            },
        )?;
        match read_frame(&mut stream, 4096)? {
            Reply::Here { hello } => self.record(hello, *address.ip()),
            Reply::Error { message } => Err(message.into()),
            _ => Err("对方没有返回设备信息".into()),
        }
    }

    pub fn send_text(&self, peer: Uuid, id: Uuid, text: String) -> Result<()> {
        if text.trim().is_empty() || text.len() > MAX_TEXT_BYTES {
            return Err("请输入消息，单条消息最多 64 KiB".into());
        }
        if self.store.message_exists(peer, id, true)? {
            return Ok(());
        }
        let payload = Payload::Text { id, text };
        self.deliver(peer, &payload, None, &mut |_, _| {})?;
        self.insert(peer, &Message::new(payload, true, None))?;
        Ok(())
    }

    pub fn send_file(
        &self,
        peer: Uuid,
        id: Uuid,
        path: &Path,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<()> {
        if self.store.message_exists(peer, id, true)? {
            return Ok(());
        }
        let mut source = File::open(path).map_err(|error| format!("无法读取附件：{error}"))?;
        let metadata = source.metadata()?;
        if !metadata.is_file() {
            return Err("请选择文件，文件夹可以打包后发送".into());
        }
        if metadata.len() > MAX_FILE_BYTES {
            return Err("单个文件最大支持 1 GiB".into());
        }
        let name = file_name(&path.file_name().ok_or("附件没有文件名")?.to_string_lossy());
        let mut staged = self.stage()?;
        let size = io::copy(
            &mut (&mut source).take(MAX_FILE_BYTES + 1),
            staged.as_file_mut(),
        )?;
        if size > MAX_FILE_BYTES {
            return Err("单个文件最大支持 1 GiB".into());
        }
        let payload = Payload::File { id, name, size };
        self.deliver(peer, &payload, Some(staged.as_file_mut()), &mut progress)?;
        self.commit_file(peer, payload, true, staged)?;
        Ok(())
    }

    fn endpoints(&self, peer: Uuid) -> Vec<SocketAddrV4> {
        self.live
            .lock()
            .expect("peer lock")
            .get(&peer)
            .map(|entry| {
                entry
                    .endpoints
                    .iter()
                    .filter(|(_, seen)| seen.elapsed() < PRESENCE_TTL)
                    .map(|(addr, _)| *addr)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn deliver(
        &self,
        peer: Uuid,
        payload: &Payload,
        mut file: Option<&mut File>,
        progress: &mut impl FnMut(u64, u64),
    ) -> Result<()> {
        let endpoints = self.endpoints(peer);
        if endpoints.is_empty() {
            return Err("对方暂时离线，等对方上线后再试".into());
        }
        let request = Request {
            from: self.hello(),
            to: Some(peer),
            payload: payload.clone(),
        };
        let mut failure = String::new();
        for address in endpoints {
            let mut stream = match connect(address, Duration::from_millis(1600)) {
                Ok(stream) => stream,
                Err(error) => {
                    failure = error.to_string();
                    continue;
                }
            };
            match send_request(&mut stream, &request).and_then(|_| read_frame(&mut stream, 4096)) {
                Ok(Reply::Stored) => return Ok(()),
                Ok(Reply::Error { message }) => {
                    failure = message;
                    continue;
                }
                Ok(Reply::Ready) => {
                    let (Some(file), Payload::File { size, .. }) = (file.as_deref_mut(), payload)
                    else {
                        return Err("对方返回了意外的传输响应".into());
                    };
                    file.rewind()?;
                    let sent = transfer(file, &mut stream, *size, progress);
                    match sent.and_then(|_| read_frame(&mut stream, 4096)) {
                        Ok(Reply::Stored) => return Ok(()),
                        Ok(Reply::Error { message }) => failure = message,
                        Ok(_) => failure = "对方未确认接收".into(),
                        Err(error) => failure = error.to_string(),
                    }
                }
                Ok(_) => failure = "对方返回了意外的响应".into(),
                Err(error) => failure = error.to_string(),
            }
        }
        Err(format!("发送失败：{failure}").into())
    }

    fn inbound(&self, mut stream: TcpStream, ip: Ipv4Addr) -> Result<()> {
        configure(&stream)?;
        let result = self.handle_request(&mut stream, ip);
        if let Err(error) = result {
            let _ = write_frame(
                &mut stream,
                &Reply::Error {
                    message: error.to_string(),
                },
            );
        }
        Ok(())
    }

    fn handle_request(&self, stream: &mut TcpStream, ip: Ipv4Addr) -> Result<()> {
        let mut magic = [0; 8];
        stream.read_exact(&mut magic)?;
        if magic != MAGIC {
            return Err("邻讯协议版本不匹配".into());
        }
        let Request { from, to, payload } = read_frame(stream, MAX_TEXT_BYTES * 6 + 4096)?;
        let peer = from.device.id;
        if matches!(payload, Payload::Probe) {
            self.record(from, ip)?;
            return write_frame(
                stream,
                &Reply::Here {
                    hello: self.hello(),
                },
            );
        }
        if to != Some(self.local.device.id) {
            return Err("此地址上的设备已变更，请刷新设备列表".into());
        }
        self.record(from, ip)?;
        match payload {
            Payload::Text { id, ref text } => {
                if id.is_nil() || text.trim().is_empty() || text.len() > MAX_TEXT_BYTES {
                    return Err("消息内容不合法或过长".into());
                }
                self.insert(peer, &Message::new(payload, false, None))?;
            }
            Payload::File { id, name, size } => {
                if id.is_nil() || size > MAX_FILE_BYTES {
                    return Err("无法接收此附件，单个文件最大支持 1 GiB".into());
                }
                if self.store.message_exists(peer, id, false)? {
                    return write_frame(stream, &Reply::Stored);
                }
                let mut staged = self.stage()?;
                write_frame(stream, &Reply::Ready)?;
                transfer(stream, staged.as_file_mut(), size, &mut |_, _| {})?;
                self.commit_file(
                    peer,
                    Payload::File {
                        id,
                        name: file_name(&name),
                        size,
                    },
                    false,
                    staged,
                )?;
            }
            Payload::Avatar { version } => {
                let png = self
                    .store
                    .avatar(self.local.device.id, version)?
                    .ok_or("头像已经更换")?;
                write_frame(stream, &Reply::Avatar { size: png.len() })?;
                stream.write_all(&png)?;
                return Ok(());
            }
            Payload::Probe => unreachable!(),
        }
        write_frame(stream, &Reply::Stored)
    }

    fn insert(&self, peer: Uuid, message: &Message) -> Result<bool> {
        let inserted = self.store.insert(peer, message)?;
        if inserted {
            self.changed();
            if !message.outgoing {
                self.unread_changed();
            }
        }
        Ok(inserted)
    }

    fn stage(&self) -> Result<NamedTempFile> {
        Ok(Builder::new()
            .prefix(".transfer-")
            .tempfile_in(&self.store.attachments)?)
    }

    fn commit_file(
        &self,
        peer: Uuid,
        payload: Payload,
        outgoing: bool,
        file: NamedTempFile,
    ) -> Result<()> {
        file.as_file().sync_all()?;
        let key = Uuid::new_v4().to_string();
        let destination = self.store.attachments.join(&key);
        file.persist_noclobber(&destination)?;
        let saved = self.insert(peer, &Message::new(payload, outgoing, Some(key)));
        if !matches!(saved, Ok(true)) {
            let _ = fs::remove_file(destination);
        }
        saved.map(|_| ())
    }

    fn start_task(self: &Arc<Self>, name: &str, task: impl FnOnce(&Core) + Send + 'static) {
        if self.tasks.fetch_add(1, Ordering::AcqRel) >= MAX_CONNECTIONS {
            self.tasks.fetch_sub(1, Ordering::AcqRel);
            return;
        }
        let core = Arc::clone(self);
        if thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                task(&core);
                core.tasks.fetch_sub(1, Ordering::AcqRel);
            })
            .is_err()
        {
            self.tasks.fetch_sub(1, Ordering::AcqRel);
        }
    }

    fn set_discovery_status(&self, status: Option<String>) {
        let mut current = self.discovery_status.lock().expect("discovery status lock");
        if *current != status {
            *current = status;
            self.changed();
        }
    }
}

fn networks() -> Vec<Ifv4Addr> {
    let mut networks: Vec<_> = get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|interface| interface.is_oper_up())
        .filter_map(|interface| match interface.addr {
            IfAddr::V4(address) => Some(address),
            IfAddr::V6(_) => None,
        })
        .collect();
    networks.sort_by_key(|network| {
        (
            network.ip.is_loopback(),
            network.broadcast.is_none(),
            network.ip.is_link_local(),
            network.ip,
        )
    });
    networks.dedup_by_key(|network| network.ip);
    networks
}

fn accept_connections(core: Weak<Core>, listener: TcpListener) {
    for result in listener.incoming() {
        let Some(core) = core.upgrade() else { return };
        let Ok(stream) = result else {
            thread::sleep(Duration::from_millis(500));
            continue;
        };
        let Ok(SocketAddr::V4(remote)) = stream.peer_addr() else {
            continue;
        };
        if core.local_address(*remote.ip()) {
            core.start_task("lanxun-transfer", move |core| {
                let _ = core.inbound(stream, *remote.ip());
            });
        }
    }
}

fn discovery_socket(port: u16) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(Duration::from_millis(500)))?;
    socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())?;
    Ok(socket.into())
}

fn discover(core: Weak<Core>, port: u16) {
    let mut socket = None;
    let mut next_announcement = Instant::now();
    let mut next_probe = Instant::now();
    let mut buffer = [0; 2048];
    loop {
        let Some(active) = core.upgrade() else { return };
        let now = Instant::now();
        let requested = active.announce_requested.swap(false, Ordering::AcqRel);
        if requested || now >= next_announcement {
            next_announcement = now + ANNOUNCE_INTERVAL;
            let updated = networks();
            let mut current = active.networks.lock().expect("interface lock");
            if *current != updated {
                *current = updated;
                active.changed();
            }
            if socket.is_none() {
                match discovery_socket(port) {
                    Ok(open) => {
                        socket = Some(open);
                        active.set_discovery_status(None);
                    }
                    Err(error) => {
                        active.set_discovery_status(Some(format!("自动发现不可用：{error}")))
                    }
                }
            }
            if let Some(socket) = &socket {
                let mut targets: Vec<_> = current
                    .iter()
                    .filter_map(|network| network.broadcast)
                    .collect();
                targets.push(Ipv4Addr::BROADCAST);
                targets.sort_unstable();
                targets.dedup();
                if let Ok(packet) = serde_json::to_vec(&Announcement {
                    service: "lanxun/1".into(),
                    hello: active.hello(),
                }) {
                    for target in targets {
                        let _ = socket.send_to(&packet, SocketAddrV4::new(target, port));
                    }
                }
            }
            drop(current);
            active.expire();
        }
        if now >= next_probe {
            next_probe = now + PROBE_INTERVAL;
            if let Ok(addresses) = active.store.manual_hosts() {
                for address in addresses {
                    let online = active.live.lock().expect("peer lock").values().any(|peer| {
                        peer.endpoints.iter().any(|(endpoint, seen)| {
                            *endpoint == address && seen.elapsed() < Duration::from_secs(5)
                        })
                    });
                    if !online {
                        active.start_task("lanxun-probe", move |core| {
                            let _ = core.probe(address, Duration::from_millis(1100));
                        });
                    }
                }
            }
        }
        if let Some(socket) = &socket {
            drop(active);
            if let Ok((size, SocketAddr::V4(sender))) = socket.recv_from(&mut buffer) {
                let Some(active) = core.upgrade() else { return };
                if let Ok(announcement) = serde_json::from_slice::<Announcement>(&buffer[..size]) {
                    if announcement.service == "lanxun/1"
                        && active.local_address(*sender.ip())
                        && announcement.hello.device.id != active.local.device.id
                    {
                        let _ = active.record(announcement.hello, *sender.ip());
                    }
                }
            }
        } else {
            drop(active);
            thread::sleep(Duration::from_millis(500));
        }
    }
}

fn connect(address: SocketAddrV4, timeout: Duration) -> Result<TcpStream> {
    let stream = TcpStream::connect_timeout(&address.into(), timeout)?;
    configure(&stream)?;
    Ok(stream)
}

fn configure(stream: &TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))
}

fn send_request(stream: &mut TcpStream, request: &Request) -> Result<()> {
    stream.write_all(&MAGIC)?;
    write_frame(stream, request)
}

fn write_frame(stream: &mut TcpStream, value: &impl Serialize) -> Result<()> {
    let data = serde_json::to_vec(value)?;
    stream.write_all(&(data.len() as u32).to_be_bytes())?;
    stream.write_all(&data)?;
    Ok(())
}

fn read_frame<T: DeserializeOwned>(stream: &mut TcpStream, limit: usize) -> Result<T> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let size = u32::from_be_bytes(length) as usize;
    if size == 0 || size > limit {
        return Err("协议数据长度无效".into());
    }
    let mut data = vec![0; size];
    stream.read_exact(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}

fn transfer(
    source: &mut impl Read,
    destination: &mut impl Write,
    size: u64,
    progress: &mut impl FnMut(u64, u64),
) -> Result<()> {
    let mut buffer = vec![0; 128 * 1024];
    let mut done = 0;
    let mut last = Instant::now();
    progress(0, size);
    while done < size {
        let count = ((size - done) as usize).min(buffer.len());
        let read = source.read(&mut buffer[..count])?;
        if read == 0 {
            return Err("传输提前结束，附件未保存".into());
        }
        destination.write_all(&buffer[..read])?;
        done += read as u64;
        if last.elapsed() >= Duration::from_millis(150) || done == size {
            progress(done, size);
            last = Instant::now();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn available_udp_port() -> u16 {
        UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    fn wait_for(mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(7);
        while !condition() {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for peer state"
            );
            thread::sleep(Duration::from_millis(45));
        }
    }

    fn loopback(core: &Core) -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, core.local.port)
    }

    #[test]
    fn direct_chat_transfers_files_and_keeps_history_across_restart() {
        let linux_home = tempfile::tempdir().unwrap();
        let windows_home = tempfile::tempdir().unwrap();
        let linux = Core::start(
            linux_home.path(),
            "chsu".into(),
            None,
            0,
            available_udp_port(),
        )
        .unwrap();
        let windows = Core::start(
            windows_home.path(),
            "wel".into(),
            None,
            0,
            available_udp_port(),
        )
        .unwrap();
        let chsu = linux.local.device.id;
        let wel = windows.local.device.id;
        assert_ne!(chsu, wel);
        linux
            .connect_address(&loopback(&windows).to_string())
            .unwrap();
        assert_eq!(
            windows.overview(None).unwrap().unwrap().contacts[0]
                .device
                .name,
            "chsu"
        );

        let id = Uuid::new_v4();
        linux
            .send_text(wel, id, "你好，wel！\n再发个文件 👍".into())
            .unwrap();
        linux
            .send_text(wel, id, "你好，wel！\n再发个文件 👍".into())
            .unwrap();
        windows
            .send_text(chsu, Uuid::new_v4(), "收到了 ✅".into())
            .unwrap();
        let data: Vec<_> = (0..2_097_355).map(|offset| (offset % 251) as u8).collect();
        let target = linux_home.path().join("资料.md");
        fs::write(&target, &data).unwrap();
        let mut last_progress = 0;
        let file_id = Uuid::new_v4();
        linux
            .send_file(wel, file_id, &target, |done, _| last_progress = done)
            .unwrap();
        assert_eq!(last_progress, data.len() as u64);
        let messages = windows.store.history(chsu, None, None).unwrap();
        assert_eq!(messages.len(), 3);
        assert_eq!(
            messages[0].text.as_deref(),
            Some("你好，wel！\n再发个文件 👍")
        );
        assert_eq!(messages[2].file_size, Some(data.len() as u64));
        let (attachment, name) = windows.store.attachment(messages[2].seq).unwrap();
        assert_eq!(name, "资料.md");
        assert_eq!(fs::read(attachment).unwrap(), data);
        assert_eq!(
            windows.overview(None).unwrap().unwrap().contacts[0].unread,
            2
        );
        assert!(windows.store.mark_read(chsu, messages[2].seq).unwrap());
        let endpoint = loopback(&windows);
        let weak = Arc::downgrade(&windows);
        drop(windows);
        wait_for(|| weak.strong_count() == 0);
        let _ = TcpStream::connect(endpoint);
        let reopened = Store::open(windows_home.path()).unwrap();
        assert_eq!(reopened.id().unwrap(), wel);
        assert_eq!(reopened.contacts().unwrap()[0].unread, 0);
        let transcript = reopened.transcript(chsu, "wel").unwrap();
        assert!(transcript.contains("[附件] 资料.md"));
        assert!(transcript.contains("收到了 ✅"));
    }

    #[test]
    fn profile_updates_keep_local_remarks_and_badge_counts() {
        let alice_home = tempfile::tempdir().unwrap();
        let bob_home = tempfile::tempdir().unwrap();
        let alice = Core::start(
            alice_home.path(),
            "alice".into(),
            Some("desk-pc".into()),
            0,
            available_udp_port(),
        )
        .unwrap();
        let bob = Core::start(
            bob_home.path(),
            "bob".into(),
            Some("laptop".into()),
            0,
            available_udp_port(),
        )
        .unwrap();
        let alice_id = alice.local.device.id;
        let bob_id = bob.local.device.id;
        bob.connect_address(&loopback(&alice).to_string()).unwrap();
        assert_eq!(
            bob.overview(None).unwrap().unwrap().contacts[0]
                .device
                .display_id(),
            "desk-pc"
        );
        bob.set_remark(alice_id, "  书房电脑  ").unwrap();

        let picture = alice_home.path().join("profile.png");
        image::RgbaImage::from_pixel(150, 95, image::Rgba([214, 41, 66, 255]))
            .save(&picture)
            .unwrap();
        let png = crate::avatar::from_file(&picture).unwrap();
        alice.set_avatar(Some(png)).unwrap();
        bob.probe(loopback(&alice), Duration::from_secs(1)).unwrap();
        let profile = &bob.overview(None).unwrap().unwrap().contacts[0];
        assert_eq!(profile.remark, "书房电脑");
        assert_eq!(
            alice.overview(None).unwrap().unwrap().contacts[0].remark,
            ""
        );
        let avatar_id = profile.device.avatar_id.unwrap();
        let received = bob.avatar(alice_id, avatar_id).unwrap().unwrap();
        let decoded = image::load_from_memory(&received).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (96, 96));
        assert_eq!(
            bob.store.avatar(alice_id, avatar_id).unwrap().unwrap(),
            received
        );

        let notification = bob.subscribe_unread();
        notification.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(bob.store.unread_count().unwrap(), 0);
        let text_id = Uuid::new_v4();
        alice.send_text(bob_id, text_id, "你好".into()).unwrap();
        notification.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(bob.store.unread_count().unwrap(), 1);
        alice.send_text(bob_id, text_id, "你好".into()).unwrap();
        assert!(notification.try_recv().is_err());
        let through = bob.store.history(alice_id, None, None).unwrap()[0].seq;
        bob.mark_read(alice_id, through).unwrap();
        notification.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(bob.store.unread_count().unwrap(), 0);

        alice.set_avatar(None).unwrap();
        bob.probe(loopback(&alice), Duration::from_secs(1)).unwrap();
        let snapshot = bob.overview(None).unwrap().unwrap();
        assert_eq!(snapshot.contacts[0].device.avatar_id, None);
        assert_eq!(snapshot.contacts[0].remark, "书房电脑");
    }

    #[test]
    fn old_frames_without_profile_fields_remain_readable() {
        let frame = r#"{"device":{"id":"358936e0-cb27-448a-9180-0889ccc5de48","name":"chsu","platform":"linux"},"port":42764}"#;
        let hello: Hello = serde_json::from_str(frame).unwrap();
        assert_eq!(hello.device.display_id(), "chsu");
        assert_eq!(hello.device.avatar_id, None);
        assert_eq!(
            serde_json::to_value(hello).unwrap(),
            serde_json::from_str::<serde_json::Value>(frame).unwrap()
        );
    }

    #[test]
    fn interrupted_file_is_removed_without_a_history_entry() {
        let home = tempfile::tempdir().unwrap();
        let receiver =
            Core::start(home.path(), "wel".into(), None, 0, available_udp_port()).unwrap();
        let sender = Hello {
            device: Device {
                id: Uuid::new_v4(),
                name: "chsu".into(),
                platform: "linux".into(),
                device_name: None,
                avatar_id: None,
            },
            port: CHAT_PORT,
        };
        let mut connection = connect(loopback(&receiver), Duration::from_secs(1)).unwrap();
        send_request(
            &mut connection,
            &Request {
                to: Some(receiver.local.device.id),
                from: sender.clone(),
                payload: Payload::File {
                    id: Uuid::new_v4(),
                    name: "part.docx".into(),
                    size: 64,
                },
            },
        )
        .unwrap();
        assert!(matches!(
            read_frame(&mut connection, 4096).unwrap(),
            Reply::Ready
        ));
        connection.write_all(b"partial file").unwrap();
        connection.shutdown(std::net::Shutdown::Write).unwrap();
        assert!(matches!(
            read_frame(&mut connection, 4096).unwrap(),
            Reply::Error { .. }
        ));
        assert!(receiver
            .store
            .history(sender.device.id, None, None)
            .unwrap()
            .is_empty());
        assert_eq!(
            fs::read_dir(&receiver.store.attachments).unwrap().count(),
            0
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn broadcast_discovers_both_devices_without_an_address() {
        let first_home = tempfile::tempdir().unwrap();
        let second_home = tempfile::tempdir().unwrap();
        let port = available_udp_port();
        let first = Core::start(first_home.path(), "chsu".into(), None, 0, port).unwrap();
        let second = Core::start(second_home.path(), "wel".into(), None, 0, port).unwrap();
        wait_for(|| {
            first
                .overview(None)
                .unwrap()
                .unwrap()
                .contacts
                .iter()
                .any(|contact| contact.device.id == second.local.device.id)
                && second
                    .overview(None)
                    .unwrap()
                    .unwrap()
                    .contacts
                    .iter()
                    .any(|contact| contact.device.id == first.local.device.id)
        });
        first
            .send_text(second.local.device.id, Uuid::new_v4(), "你好！".into())
            .unwrap();
        let messages = second
            .store
            .history(first.local.device.id, None, None)
            .unwrap();
        assert_eq!(messages[0].text.as_deref(), Some("你好！"));
    }
}
