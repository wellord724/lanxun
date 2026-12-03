#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod avatar;
mod badge;
mod model;
mod network;
mod store;

use base64::{engine::general_purpose::STANDARD, Engine};
use model::{display_name, Message, Overview};
use network::{Core, CHAT_PORT, DISCOVERY_PORT};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{ipc::Channel, AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

type CommandResult<T> = std::result::Result<T, String>;

async fn background<T, F>(operation: F) -> CommandResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> store::Result<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || operation().map_err(|error| error.to_string()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn overview(state: State<'_, Arc<Core>>, revision: Option<u64>) -> CommandResult<Option<Overview>> {
    state.overview(revision).map_err(|error| error.to_string())
}

#[tauri::command]
fn refresh(state: State<'_, Arc<Core>>) {
    state.refresh();
}

#[tauri::command]
async fn connect_address(state: State<'_, Arc<Core>>, address: String) -> CommandResult<()> {
    let core = Arc::clone(&state);
    background(move || core.connect_address(&address)).await
}

#[tauri::command]
fn history(
    state: State<'_, Arc<Core>>,
    peer: Uuid,
    before: Option<i64>,
    after: Option<i64>,
) -> CommandResult<Vec<Message>> {
    state
        .store
        .history(peer, before, after)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn mark_read(state: State<'_, Arc<Core>>, peer: Uuid, through: i64) -> CommandResult<()> {
    state
        .mark_read(peer, through)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn set_remark(state: State<'_, Arc<Core>>, peer: Uuid, remark: String) -> CommandResult<()> {
    state
        .set_remark(peer, &remark)
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn choose_avatar(
    state: State<'_, Arc<Core>>,
    app: AppHandle,
    window: WebviewWindow,
) -> CommandResult<bool> {
    let core = Arc::clone(&state);
    background(move || {
        let Some(path) = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("选择头像")
            .add_filter("图片", &["png", "jpg", "jpeg", "webp", "gif"])
            .blocking_pick_file()
        else {
            return Ok(false);
        };
        let png = avatar::from_file(&path.into_path()?)?;
        core.set_avatar(Some(png))?;
        Ok(true)
    })
    .await
}

#[tauri::command]
fn clear_avatar(state: State<'_, Arc<Core>>) -> CommandResult<()> {
    state.set_avatar(None).map_err(|error| error.to_string())
}

#[tauri::command]
async fn avatar_image(
    state: State<'_, Arc<Core>>,
    peer: Uuid,
    version: Uuid,
) -> CommandResult<Option<String>> {
    let core = Arc::clone(&state);
    background(move || {
        Ok(core
            .avatar(peer, version)?
            .map(|png| format!("data:image/png;base64,{}", STANDARD.encode(png))))
    })
    .await
}

#[tauri::command]
async fn transcript(state: State<'_, Arc<Core>>, peer: Uuid) -> CommandResult<String> {
    let core = Arc::clone(&state);
    background(move || core.store.transcript(peer, core.name())).await
}

#[tauri::command]
async fn send_text(
    state: State<'_, Arc<Core>>,
    peer: Uuid,
    id: Uuid,
    text: String,
) -> CommandResult<()> {
    let core = Arc::clone(&state);
    background(move || core.send_text(peer, id, text)).await
}

#[tauri::command]
async fn pick_attachments(app: AppHandle, window: WebviewWindow) -> CommandResult<Vec<PathBuf>> {
    background(move || {
        let paths = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("选择附件")
            .blocking_pick_files()
            .unwrap_or_default();
        Ok(paths
            .into_iter()
            .map(|path| path.into_path())
            .collect::<std::result::Result<_, _>>()?)
    })
    .await
}

#[derive(Clone, serde::Serialize)]
struct Progress {
    done: u64,
    total: u64,
}

#[tauri::command]
async fn send_attachment(
    state: State<'_, Arc<Core>>,
    peer: Uuid,
    id: Uuid,
    path: PathBuf,
    progress: Channel<Progress>,
) -> CommandResult<()> {
    let core = Arc::clone(&state);
    background(move || {
        core.send_file(peer, id, &path, |done, total| {
            let _ = progress.send(Progress { done, total });
        })
    })
    .await
}

#[tauri::command]
async fn save_attachment(
    state: State<'_, Arc<Core>>,
    app: AppHandle,
    window: WebviewWindow,
    seq: i64,
) -> CommandResult<bool> {
    let core = Arc::clone(&state);
    background(move || {
        let (path, name) = core.store.attachment(seq)?;
        let Some(destination) = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("另存附件")
            .set_file_name(name)
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let destination = destination.into_path()?;
        save_copy(&path, &destination)?;
        Ok(true)
    })
    .await
}

fn save_copy(source: &Path, destination: &Path) -> store::Result<()> {
    let parent = destination.parent().ok_or("选择的路径无效")?;
    let mut input = std::fs::File::open(source)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    std::io::copy(&mut input, staged.as_file_mut())?;
    staged.as_file().sync_all()?;
    staged.persist(destination)?;
    Ok(())
}

#[tauri::command]
async fn image_preview(state: State<'_, Arc<Core>>, seq: i64) -> CommandResult<String> {
    let core = Arc::clone(&state);
    background(move || {
        let (path, _) = core.store.attachment(seq)?;
        if std::fs::metadata(&path)?.len() > 32 * 1024 * 1024 {
            return Err("图片过大，另存后可查看原图".into());
        }
        let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8_192);
        limits.max_image_height = Some(8_192);
        limits.max_alloc = Some(96 * 1024 * 1024);
        reader.limits(limits);
        let image = reader.decode()?;
        let image = if image.width() > 780 || image.height() > 540 {
            image.thumbnail(780, 540)
        } else {
            image
        };
        let mut buffer = Cursor::new(Vec::new());
        image.write_to(&mut buffer, image::ImageFormat::Png)?;
        Ok(format!(
            "data:image/png;base64,{}",
            STANDARD.encode(buffer.into_inner())
        ))
    })
    .await
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let root = app.path().app_local_data_dir()?;
            let name = whoami::username()
                .ok()
                .or_else(|| std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).ok())
                .map(|account| display_name(&account, 80))
                .filter(|account| !account.is_empty())
                .unwrap_or_else(|| "用户".into());
            let device_name = whoami::hostname()
                .ok()
                .map(|hostname| display_name(&hostname, 80))
                .filter(|hostname| !hostname.is_empty());
            let core = Core::start(&root, name, device_name, CHAT_PORT, DISCOVERY_PORT).map_err(
                |error| {
                    let message = format!("无法启动邻讯：{error}");
                    eprintln!("{message}");
                    std::io::Error::other(message)
                },
            )?;
            if let Some(window) = app.get_webview_window("main") {
                if let Err(error) = badge::start(window, &core) {
                    eprintln!("无法更新系统未读角标：{error}");
                }
            }
            app.manage(core);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            overview,
            refresh,
            connect_address,
            history,
            mark_read,
            set_remark,
            choose_avatar,
            clear_avatar,
            avatar_image,
            transcript,
            send_text,
            pick_attachments,
            send_attachment,
            save_attachment,
            image_preview
        ])
        .run(tauri::generate_context!())
        .expect("无法运行邻讯");
}
