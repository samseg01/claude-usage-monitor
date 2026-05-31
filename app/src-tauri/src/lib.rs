// Backend Tauri — tray icon (com %) + flyout + comandos sobre claude-usage-core.
use claude_usage_core::{Config, Report};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, PhysicalPosition, WebviewWindow, WindowEvent,
};
use tauri_plugin_autostart::{ManagerExt, MacosLauncher};

fn app_cfg() -> Config {
    let mut c = Config::default();
    c.allow_login = false; // a GUI controla o login explicitamente
    c
}

#[tauri::command]
async fn get_usage(force_refresh: bool) -> Result<Report, String> {
    tauri::async_runtime::spawn_blocking(move || {
        claude_usage_core::get_usage_with(&app_cfg(), force_refresh).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn login() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        claude_usage_core::force_login(&Config::default()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Atualiza o ícone da bandeja com a % da janela de 5h (chamado pelo front).
#[tauri::command]
fn update_tray(app: tauri::AppHandle, pct: Option<f64>) {
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_icon(Some(tray_icon_image(pct)));
        let tip = match pct {
            Some(p) => format!("Claude — 5h: {:.0}%", p),
            None => "Claude usage".to_string(),
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

// ---- desenho do ícone da bandeja (RGBA 64x64, sem libs externas) ----
const FONT3X5: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111], // 0
    [0b010, 0b110, 0b010, 0b010, 0b111], // 1
    [0b111, 0b001, 0b111, 0b100, 0b111], // 2
    [0b111, 0b001, 0b111, 0b001, 0b111], // 3
    [0b101, 0b101, 0b111, 0b001, 0b001], // 4
    [0b111, 0b100, 0b111, 0b001, 0b111], // 5
    [0b111, 0b100, 0b111, 0b101, 0b111], // 6
    [0b111, 0b001, 0b001, 0b010, 0b010], // 7
    [0b111, 0b101, 0b111, 0b101, 0b111], // 8
    [0b111, 0b101, 0b111, 0b001, 0b111], // 9
];

fn tray_icon_image(util: Option<f64>) -> Image<'static> {
    const N: i32 = 64;
    let mut buf = vec![0u8; (N * N * 4) as usize]; // transparente

    let (r, g, b) = match util {
        None => (120u8, 120u8, 120u8),
        Some(u) if u >= 90.0 => (217, 45, 32),  // vermelho
        Some(u) if u >= 70.0 => (224, 170, 40), // âmbar
        Some(_) => (60, 180, 90),               // verde
    };

    // círculo de fundo
    let (cx, cy, rad) = (N as f32 / 2.0, N as f32 / 2.0, 31.0f32);
    for y in 0..N {
        for x in 0..N {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= rad * rad {
                let i = ((y * N + x) * 4) as usize;
                buf[i] = r;
                buf[i + 1] = g;
                buf[i + 2] = b;
                buf[i + 3] = 255;
            }
        }
    }

    // dígitos (branco)
    let s = match util {
        Some(u) => (u.round() as i64).clamp(0, 999).to_string(),
        None => String::new(),
    };
    let digits: Vec<usize> = s.chars().filter_map(|c| c.to_digit(10).map(|d| d as usize)).collect();
    if !digits.is_empty() {
        let count = digits.len() as i32;
        let scale = (52 / (4 * count - 1)).max(2);
        let gap = scale;
        let total_w = count * 3 * scale + (count - 1) * gap;
        let total_h = 5 * scale;
        let mut x0 = (N - total_w) / 2;
        let y0 = (N - total_h) / 2;
        for d in digits {
            let glyph = FONT3X5[d];
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..3 {
                    if (bits >> (2 - col)) & 1 == 1 {
                        for yy in 0..scale {
                            for xx in 0..scale {
                                let px = x0 + col * scale + xx;
                                let py = y0 + row as i32 * scale + yy;
                                if px >= 0 && py >= 0 && px < N && py < N {
                                    let i = ((py * N + px) * 4) as usize;
                                    buf[i] = 255;
                                    buf[i + 1] = 255;
                                    buf[i + 2] = 255;
                                    buf[i + 3] = 255;
                                }
                            }
                        }
                    }
                }
            }
            x0 += 3 * scale + gap;
        }
    }

    Image::new_owned(buf, N as u32, N as u32)
}

// ---- posicionamento / show ----
fn position_bottom_right(win: &WebviewWindow) {
    if let Ok(Some(monitor)) = win.current_monitor() {
        let m_size = monitor.size();
        let m_pos = monitor.position();
        if let Ok(w_size) = win.outer_size() {
            let x = m_pos.x + m_size.width as i32 - w_size.width as i32 - 12;
            let y = m_pos.y + m_size.height as i32 - w_size.height as i32 - 56;
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    }
}

fn show_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        position_bottom_right(&win);
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn toggle_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        } else {
            position_bottom_right(&win);
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // instancia unica: 2a execucao apenas foca a janela existente
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None::<Vec<&str>>,
        ))
        .invoke_handler(tauri::generate_handler![get_usage, login, update_tray])
        .on_window_event(|window, event| match event {
            // fechar apenas esconde (vive na bandeja)
            WindowEvent::CloseRequested { api, .. } => {
                let _ = window.hide();
                api.prevent_close();
            }
            // hide-on-blur: some ao clicar fora (comportamento de flyout).
            // CLAUDE_USAGE_PIN=1 desativa (fixa a janela aberta).
            WindowEvent::Focused(false) => {
                if std::env::var_os("CLAUDE_USAGE_PIN").is_none() {
                    let _ = window.hide();
                }
            }
            _ => {}
        })
        .setup(|app| {
            let _ = app.autolaunch().enable();

            let open = MenuItem::with_id(app, "open", "Abrir", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;

            let _tray = TrayIconBuilder::with_id("main")
                .icon(tray_icon_image(None))
                .tooltip("Claude usage")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_window(tray.app_handle());
                    }
                })
                .build(app)?;

            if let Some(win) = app.get_webview_window("main") {
                position_bottom_right(&win);
                let _ = win.set_focus();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
