#![windows_subsystem = "windows"]

use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const BG: Color32 = Color32::from_rgb(7, 10, 14);
const SURFACE: Color32 = Color32::from_rgb(16, 22, 30);
const SURFACE2: Color32 = Color32::from_rgb(22, 30, 40);
const ACCENT: Color32 = Color32::from_rgb(34, 211, 238);
const ACCENT_DIM: Color32 = Color32::from_rgb(20, 120, 140);
const TEXT: Color32 = Color32::from_rgb(234, 240, 247);
const TEXT2: Color32 = Color32::from_rgb(142, 154, 170);
const GREEN: Color32 = Color32::from_rgb(80, 210, 140);
const RED: Color32 = Color32::from_rgb(255, 110, 110);

static PAYLOAD: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/payload/AtlasClient-win64.zip"));

#[derive(Clone)]
enum State {
    Ready,
    Installing,
    Done(String),
    Error(String),
}

struct SetupApp {
    install_dir: String,
    desktop_shortcut: bool,
    startmenu_shortcut: bool,
    launch_after: bool,
    state: Arc<Mutex<State>>,
}

impl Default for SetupApp {
    fn default() -> Self {
        let default_dir = std::env::var("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("Atlas"))
            .unwrap_or_else(|_| PathBuf::from(r"C:\Atlas"))
            .to_string_lossy()
            .to_string();
        Self {
            install_dir: default_dir,
            desktop_shortcut: true,
            startmenu_shortcut: true,
            launch_after: true,
            state: Arc::new(Mutex::new(State::Ready)),
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 460.0])
            .with_min_inner_size([640.0, 460.0])
            .with_resizable(false)
            .with_title("РЈСЃС‚Р°РЅРѕРІРєР° Atlas"),
        ..Default::default()
    };
    eframe::run_native("Atlas Setup", options, Box::new(|cc| {
        setup_fonts(&cc.egui_ctx);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = BG;
        style.visuals.extreme_bg_color = SURFACE2;
        cc.egui_ctx.set_style(style);
        Ok(Box::new(SetupApp::default()))
    }))
}

fn setup_fonts(ctx: &egui::Context) {
    // use default fonts; they are fine
    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(30.0));
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.0));
    style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(12.0));
    ctx.set_style(style);
}

fn accent_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(180.0, 42.0), Sense::click());
    let resp = if enabled { resp } else { resp };
    let hovered = resp.hovered() && enabled;
    let bg = if !enabled { Color32::from_rgb(30, 40, 50) } else if hovered { Color32::from_rgb(40, 230, 255) } else { ACCENT };
    let fg = if !enabled { TEXT2 } else { Color32::from_rgb(8, 16, 20) };
    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(15.0), fg);
    enabled && resp.clicked()
}

fn ghost_button(ui: &mut egui::Ui, text: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(140.0, 38.0), Sense::click());
    let hovered = resp.hovered();
    ui.painter().rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0, if hovered { ACCENT } else { Color32::from_rgb(60, 80, 95) }));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(14.0), if hovered { ACCENT } else { TEXT2 });
    resp.clicked()
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let state = self.state.lock().unwrap().clone();
        egui::CentralPanel::default().frame(Frame::none().fill(BG).inner_margin(Margin::same(28.0))).show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                // logo mark
                let (r, _) = ui.allocate_exact_size(Vec2::new(46.0, 46.0), Sense::hover());
                ui.painter().rect_stroke(r, Rounding::same(10.0), Stroke::new(1.5, ACCENT));
                ui.painter().circle_stroke(r.center(), 10.0, Stroke::new(1.5, ACCENT));
                ui.painter().circle_filled(r.center(), 3.0, ACCENT);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("ATLAS").font(FontId::proportional(30.0)).color(TEXT).strong());
                    ui.label(RichText::new("Р’Р°С€ РїРµСЂСЃРѕРЅР°Р»СЊРЅС‹Р№ РР-Р°СЃСЃРёСЃС‚РµРЅС‚").font(FontId::proportional(13.0)).color(ACCENT));
                });
            });

            ui.add_space(18.0);
            ui.painter().hline(ui.available_rect_before_wrap().x_range(), ui.cursor().top(), Stroke::new(1.0, Color32::from_rgb(30, 45, 58)));
            ui.add_space(18.0);

            ui.label(RichText::new("РЈСЃС‚Р°РЅРѕРІРєР° Atlas РЅР° СЌС‚РѕС‚ РєРѕРјРїСЊСЋС‚РµСЂ").font(FontId::proportional(18.0)).color(TEXT));
            ui.add_space(6.0);
            ui.label(RichText::new("Р”РµСЃРєС‚РѕРї-РєР»РёРµРЅС‚ Atlas: С‡Р°С‚ СЃ РР, Р°РіРµРЅС‚, СЃРѕРїСЂСЏР¶РµРЅРёРµ СЃ С‚РµР»РµС„РѕРЅРѕРј, РїРѕС‡С‚Р°.").font(FontId::proportional(13.0)).color(TEXT2));
            ui.add_space(18.0);

            // Install dir
            ui.label(RichText::new("РџР°РїРєР° СѓСЃС‚Р°РЅРѕРІРєРё").font(FontId::proportional(12.0)).color(TEXT2));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut self.install_dir)
                    .desired_width(420.0)
                    .font(FontId::proportional(14.0));
                ui.add(edit);
                if ghost_button(ui, "РћР±Р·РѕСЂ...") {
                    if let Some(p) = rfd::FileDialog::new().set_title("РџР°РїРєР° СѓСЃС‚Р°РЅРѕРІРєРё").pick_folder() {
                        self.install_dir = p.join("Atlas").to_string_lossy().to_string();
                    }
                }
            });

            ui.add_space(16.0);
            ui.checkbox(&mut self.desktop_shortcut, "РЎРѕР·РґР°С‚СЊ СЏСЂР»С‹Рє РЅР° СЂР°Р±РѕС‡РµРј СЃС‚РѕР»Рµ");
            ui.checkbox(&mut self.startmenu_shortcut, "РЎРѕР·РґР°С‚СЊ СЏСЂР»С‹Рє РІ РјРµРЅСЋ РџСѓСЃРє");
            ui.checkbox(&mut self.launch_after, "Р—Р°РїСѓСЃС‚РёС‚СЊ Atlas РїРѕСЃР»Рµ СѓСЃС‚Р°РЅРѕРІРєРё");

            ui.add_space(18.0);

            match &state {
                State::Ready => {
                    ui.horizontal(|ui| {
                        if accent_button(ui, "РЈСЃС‚Р°РЅРѕРІРёС‚СЊ", true) {
                            let dir = self.install_dir.clone();
                            let desktop = self.desktop_shortcut;
                            let startmenu = self.startmenu_shortcut;
                            let launch = self.launch_after;
                            let state = self.state.clone();
                            *state.lock().unwrap() = State::Installing;
                            std::thread::spawn(move || {
                                let res = do_install(&dir, desktop, startmenu, launch);
                                let mut s = state.lock().unwrap();
                                *s = match res {
                                    Ok(path) => State::Done(path),
                                    Err(e) => State::Error(e),
                                };
                            });
                        }
                        ui.add_space(12.0);
                        ui.label(RichText::new("Windows x64").font(FontId::proportional(12.0)).color(TEXT2));
                    });
                }
                State::Installing => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(8.0);
                        ui.label(RichText::new("РЈСЃС‚Р°РЅР°РІР»РёРІР°СЋ Atlas...").font(FontId::proportional(14.0)).color(ACCENT));
                    });
                    ctx.request_repaint();
                }
                State::Done(path) => {
                    ui.label(RichText::new("вњ“ Atlas СѓСЃС‚Р°РЅРѕРІР»РµРЅ").font(FontId::proportional(18.0)).color(GREEN));
                    ui.add_space(6.0);
                    ui.label(RichText::new(path).font(FontId::proportional(12.0)).color(TEXT2));
                    ui.add_space(12.0);
                    if ghost_button(ui, "Р—Р°РєСЂС‹С‚СЊ") {
                        std::process::exit(0);
                    }
                }
                State::Error(e) => {
                    ui.label(RichText::new("РћС€РёР±РєР° СѓСЃС‚Р°РЅРѕРІРєРё").font(FontId::proportional(16.0)).color(RED));
                    ui.add_space(6.0);
                    ui.label(RichText::new(e).font(FontId::proportional(12.0)).color(TEXT2));
                    ui.add_space(12.0);
                    if ghost_button(ui, "Р—Р°РєСЂС‹С‚СЊ") {
                        std::process::exit(0);
                    }
                }
            }

            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                ui.label(RichText::new("Atlas РЅРµ СЃРѕР±РёСЂР°РµС‚ Р»РёС€РЅРёРµ РґР°РЅРЅС‹Рµ. РўРѕРєРµРЅ Рё РЅР°СЃС‚СЂРѕР№РєРё С…СЂР°РЅСЏС‚СЃСЏ Р»РѕРєР°Р»СЊРЅРѕ.").font(FontId::proportional(11.0)).color(Color32::from_rgb(90, 105, 120)));
            });
        });
    }
}

fn do_install(dir: &str, desktop: bool, startmenu: bool, launch: bool) -> Result<String, String> {
    let dest = PathBuf::from(dir);
    std::fs::create_dir_all(&dest).map_err(|e| format!("РќРµ СѓРґР°Р»РѕСЃСЊ СЃРѕР·РґР°С‚СЊ РїР°РїРєСѓ: {e}"))?;

    // unpack embedded zip
    let reader = std::io::Cursor::new(PAYLOAD);
    let mut zip = zip::ZipArchive::new(reader).map_err(|e| format!("РђСЂС…РёРІ: {e}"))?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| format!("РђСЂС…РёРІ: {e}"))?;
        let name = file.name().replace('\\', "/");
        if name.ends_with('/') { continue; }
        // flatten top-level folder
        let rel = if let Some(pos) = name.find('/') { &name[pos+1..] } else { &name };
        if rel.is_empty() { continue; }
        // don't overwrite existing config
        if rel.eq_ignore_ascii_case("atlas_config.json") && dest.join(rel).exists() {
            continue;
        }
        let out_path = dest.join(rel);
        if let Some(parent) = out_path.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
        let mut out = std::fs::File::create(&out_path).map_err(|e| format!("Р¤Р°Р№Р» {}: {e}", rel))?;
        std::io::copy(&mut file, &mut out).map_err(|e| format!("Р—Р°РїРёСЃСЊ {}: {e}", rel))?;
    }

    let exe = dest.join("AtlasClient.exe");
    if !exe.exists() {
        return Err("РџРѕСЃР»Рµ СЂР°СЃРїР°РєРѕРІРєРё РЅРµ РЅР°Р№РґРµРЅ AtlasClient.exe".to_owned());
    }

    if desktop {
        if let Ok(d) = std::env::var("USERPROFILE") {
            let lnk_dir = PathBuf::from(d).join("Desktop");
            let _ = make_shortcut(&exe, &lnk_dir.join("Atlas.lnk"), &dest);
        }
    }
    if startmenu {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let lnk_dir = PathBuf::from(appdata).join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("Atlas");
            let _ = std::fs::create_dir_all(&lnk_dir);
            let _ = make_shortcut(&exe, &lnk_dir.join("Atlas.lnk"), &dest);
        }
    }

    // write uninstaller script
    let unins = dest.join("Uninstall Atlas.cmd");
    let _ = std::fs::write(&unins, format!("@echo off\r\necho РЈРґР°Р»РµРЅРёРµ Atlas...\r\ntaskkill /IM AtlasClient.exe /F >nul 2>nul\r\ntimeout /t 1 /nobreak >nul\r\nrmdir /S /Q \"{}\"\r\necho Р“РѕС‚РѕРІРѕ.\r\npause\r\n", dest.display()));

    if launch {
        let _ = std::process::Command::new(&exe).current_dir(&dest).spawn();
    }

    Ok(dest.display().to_string())
}

fn make_shortcut(target: &Path, lnk: &Path, workdir: &Path) -> Result<(), String> {
    // Create .lnk via PowerShell COM (no extra deps)
    let ps = format!(
        "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut('{}'); $s.TargetPath='{}'; $s.WorkingDirectory='{}'; $s.IconLocation='{},0'; $s.Description='Atlas AI Assistant'; $s.Save()",
        lnk.display().to_string().replace("'", "''"),
        target.display().to_string().replace("'", "''"),
        workdir.display().to_string().replace("'", "''"),
        target.display().to_string().replace("'", "''"),
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).to_string()) }
}

