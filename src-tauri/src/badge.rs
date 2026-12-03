use crate::network::Core;
use std::sync::Arc;
use std::thread;
use tauri::WebviewWindow;

pub fn start(window: WebviewWindow, core: &Arc<Core>) -> std::io::Result<()> {
    let receiver = core.subscribe_unread();
    let core = Arc::downgrade(core);
    thread::Builder::new()
        .name("lanxun-unread-badge".into())
        .spawn(move || {
            let mut badge = DesktopBadge {
                window,
                #[cfg(target_os = "linux")]
                session: None,
            };
            let mut displayed = None;
            while receiver.recv().is_ok() {
                let Some(core) = core.upgrade() else { break };
                let Ok(count) = core.store.unread_count() else {
                    continue;
                };
                if displayed != Some(count) && badge.update(count).is_ok() {
                    displayed = Some(count);
                }
            }
        })?;
    Ok(())
}

struct DesktopBadge {
    window: WebviewWindow,
    #[cfg(target_os = "linux")]
    session: Option<gio::DBusConnection>,
}

impl DesktopBadge {
    #[cfg(target_os = "linux")]
    fn update(&mut self, count: i64) -> crate::store::Result<()> {
        use gio::glib::{variant::ToVariant, Variant};
        use std::collections::HashMap;
        use tauri::Manager;

        // Use the installed desktop-file name. Dash to Dock and Unity receive the same signal.
        let desktop = format!("application://{}.desktop", self.window.package_info().name);
        let properties: HashMap<&str, Variant> = [
            ("count", count.to_variant()),
            ("count-visible", (count > 0).to_variant()),
        ]
        .into_iter()
        .collect();
        if self
            .session
            .as_ref()
            .is_none_or(gio::DBusConnection::is_closed)
        {
            self.session = Some(gio::bus_get_sync(
                gio::BusType::Session,
                gio::Cancellable::NONE,
            )?);
        }
        let session = self.session.as_ref().expect("session bus connected");
        session.emit_signal(
            None,
            "/com/canonical/Unity/LauncherEntry",
            "com.canonical.Unity.LauncherEntry",
            "Update",
            Some(&(desktop, properties).to_variant()),
        )?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn update(&mut self, count: i64) -> crate::store::Result<()> {
        let label = (count > 0).then(|| {
            if count > 99 {
                "99+".into()
            } else {
                count.to_string()
            }
        });
        self.window.set_badge_label(label)?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    fn update(&mut self, count: i64) -> crate::store::Result<()> {
        self.window
            .set_overlay_icon((count > 0).then(|| overlay(count)))?;
        Ok(())
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    fn update(&mut self, _count: i64) -> crate::store::Result<()> {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn overlay(count: i64) -> tauri::image::Image<'static> {
    const SIDE: usize = 32;
    const RED: [u8; 3] = [214, 41, 66];
    const GLYPHS: [[u8; 5]; 11] = [
        [0b111, 0b101, 0b101, 0b101, 0b111],
        [0b010, 0b110, 0b010, 0b010, 0b111],
        [0b111, 0b001, 0b111, 0b100, 0b111],
        [0b111, 0b001, 0b111, 0b001, 0b111],
        [0b101, 0b101, 0b111, 0b001, 0b001],
        [0b111, 0b100, 0b111, 0b001, 0b111],
        [0b111, 0b100, 0b111, 0b101, 0b111],
        [0b111, 0b001, 0b001, 0b010, 0b010],
        [0b111, 0b101, 0b111, 0b101, 0b111],
        [0b111, 0b101, 0b111, 0b001, 0b111],
        [0b000, 0b010, 0b111, 0b010, 0b000],
    ];
    let label = if count > 99 {
        "99+".to_owned()
    } else {
        count.to_string()
    };
    let scale = 5 - label.len();
    let width = scale * (label.len() * 4 - 1);
    let x_start = (SIDE - width) / 2;
    let y_start = (SIDE - 5 * scale) / 2;
    let mut rgba = vec![0; SIDE * SIDE * 4];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let distance = (x as f32 - 15.5).hypot(y as f32 - 15.5);
            let opacity = ((16.0 - distance).clamp(0.0, 1.0) * 255.0) as u8;
            let pixel = (y * SIDE + x) * 4;
            rgba[pixel..pixel + 3].copy_from_slice(&RED);
            rgba[pixel + 3] = opacity;
        }
    }
    for (column, glyph) in label.bytes().enumerate() {
        let glyph = if glyph == b'+' {
            10
        } else {
            usize::from(glyph - b'0')
        };
        for (row, bits) in GLYPHS[glyph].iter().enumerate() {
            for bit in 0..3 {
                if bits & (0b100 >> bit) == 0 {
                    continue;
                }
                let x = x_start + (column * 4 + bit) * scale;
                let y = y_start + row * scale;
                for line in y..y + scale {
                    for dot in x..x + scale {
                        let pixel = (line * SIDE + dot) * 4;
                        rgba[pixel..pixel + 4].fill(255);
                    }
                }
            }
        }
    }
    tauri::image::Image::new_owned(rgba, SIDE as u32, SIDE as u32)
}
