//! Giao diện Desktop Apple Minimalist (Native Rust · eframe/egui).
//! Light Mode mặc định (Apple Notes / Things 3) + Dark Mode macOS, Drag & Drop 0 click,
//! Ctrl+K Command Palette, Pre-Meeting Brief theo ngữ cảnh, Smart Radar & Auto-Install MCP.

use crate::i18n::Lang;
use crate::mcp_installer::{self, AiClientTarget};
use crate::storage::{action_radar, HubStore, RadarAlert};
use crate::theme::{self, *};
use crate::updater::{self, UpdateState};
use eframe::egui::{self, Color32, CornerRadius, Key, Margin, RichText, Stroke, Vec2};
use serde_json::{json, Value};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
enum ModelDownloadState {
    Idle,
    Downloading {
        model_id: String,
        pct: u64,
        msg: String,
    },
    Done {
        model_id: String,
    },
    Error {
        model_id: String,
        msg: String,
    },
}

fn model_size_hint(model_id: &str) -> &'static str {
    match model_id {
        "tinyasr-vi-int4" => "~42 MB",
        "pho-whisper-large-ct2" => "~3.0 GB",
        "pho-whisper-small-ct2" => "~500 MB",
        "pho-whisper-base-ct2" => "~150 MB",
        "quan-transcribe-1.0" => "~400 MB",
        _ => "",
    }
}

#[derive(PartialEq, Clone, Copy)]
pub enum Tab {
    Onboarding,
    Queue,
    Meetings,
    Actions,
}

impl Tab {
    pub fn from_index(idx: u8) -> Self {
        match idx {
            2 => Tab::Queue,
            3 => Tab::Meetings,
            4 => Tab::Actions,
            _ => Tab::Onboarding,
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum MeetingFilter {
    All,
    Analyzed,
    Pending,
}

#[derive(PartialEq, Clone, Copy)]
enum ActionStatusFilter {
    All,
    Todo,
    InProgress,
    Blocked,
    Done,
}

impl ActionStatusFilter {
    fn as_str(self) -> &'static str {
        match self {
            Self::All => "",
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Blocked => "blocked",
            Self::Done => "done",
        }
    }
}

fn friendly_model_name(id: &str, lang: Lang) -> &'static str {
    match id {
        "pho-whisper-large-ct2" => lang.t(
            "PhoWhisper Large (GPU · Best accuracy)",
            "PhoWhisper Large (GPU · Chuẩn nhất)",
        ),
        "tinyasr-vi-int4" => lang.t(
            "TinyASR Lite (35 MB · No GPU/Python)",
            "TinyASR Siêu nhẹ (35 MB · Không cần GPU/Python)",
        ),
        "quan-transcribe-1.0" => lang.t(
            "QUAN-Transcribe 1.0 (Fast)",
            "QUAN-Transcribe 1.0 (Siêu nhanh)",
        ),
        "pho-whisper-small-ct2" => lang.t(
            "PhoWhisper Small (CPU · Balanced)",
            "PhoWhisper Small (CPU · Cân bằng)",
        ),
        "pho-whisper-base-ct2" => lang.t(
            "PhoWhisper Base (CPU · Light)",
            "PhoWhisper Base (CPU · Nhẹ)",
        ),
        _ => lang.t("Custom", "Tùy chỉnh"),
    }
}

fn ai_summarize_prompt(meeting_id: &str, title: &str, lang: Lang) -> String {
    match lang {
        Lang::En => format!(
            "Read the meeting transcript \"{title}\" (ID: {meeting_id}) from MiTx using get_meeting_transcript, summarize key points, decisions, and action items, then save everything back with save_meeting_analysis and upsert_action_item."
        ),
        Lang::Vi => format!(
            "Hãy đọc biên bản cuộc họp \"{title}\" (ID: {meeting_id}) từ MiTx bằng get_meeting_transcript, tóm tắt các ý chính, quyết định và việc cần làm rồi lưu lại lên Sổ tay Cuộc họp bằng save_meeting_analysis và upsert_action_item."
        ),
    }
}

pub struct HubApp {
    store: Arc<HubStore>,
    port: u16,
    tab: Tab,
    lang: Lang,
    dark_mode: bool,
    pal: Palette,
    hw: Value,
    cfg: Value,
    audio: Value,
    jobs: Value,
    meetings: Value,
    actions: Value,
    clients: Vec<AiClientTarget>,
    selected_meeting_id: Option<String>,
    selected_meeting: Option<Value>,
    selected_person: Option<String>,
    meeting_filter: MeetingFilter,
    action_filter: ActionStatusFilter,
    search_query: String,
    speakers_input: String,
    selected_model: String,
    new_action_title: String,
    new_action_owner: String,
    new_action_due: String,
    show_add_action: bool,
    palette_open: bool,
    palette_query: String,
    palette_focus_pending: bool,
    known_done_jobs: std::collections::HashSet<String>,
    update_state: Arc<Mutex<UpdateState>>,
    model_dl: Arc<Mutex<ModelDownloadState>>,
    model_dl_cancel: Arc<AtomicBool>,
    toast: Option<(String, std::time::Instant)>,
}

impl HubApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        store: Arc<HubStore>,
        port: u16,
        explicit_tab: Option<Tab>,
        force_dark: Option<bool>,
        force_lang: Option<Lang>,
    ) -> Self {
        theme::setup_fonts(&cc.egui_ctx);
        let cfg = store.get_config();
        let lang = force_lang.unwrap_or_else(|| Lang::from_code(cfg["language"].as_str()));
        let dark_mode = force_dark.unwrap_or_else(|| cfg["dark_mode"].as_bool().unwrap_or(false));
        let pal = theme::apply_theme(&cc.egui_ctx, dark_mode);

        let hw = store.get_hardware();
        let selected_model = cfg["asr_model"]
            .as_str()
            .unwrap_or("tinyasr-vi-int4")
            .to_string();
        let speakers_input = cfg["speakers"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();

        let default_tab = if cfg["mcp_connected"].as_bool().unwrap_or(false)
            && cfg["asr_configured"].as_bool().unwrap_or(false)
        {
            Tab::Meetings
        } else {
            Tab::Onboarding
        };

        let is_fixtures = store.base_dir.to_string_lossy().contains("fixtures");
        let update_state = Arc::new(Mutex::new(UpdateState::Idle));

        let mut app = Self {
            store,
            port,
            tab: explicit_tab.unwrap_or(default_tab),
            lang,
            dark_mode,
            pal,
            hw,
            cfg,
            audio: json!([]),
            jobs: json!([]),
            meetings: json!([]),
            actions: json!([]),
            clients: mcp_installer::detect_clients(),
            selected_meeting_id: None,
            selected_meeting: None,
            selected_person: None,
            meeting_filter: MeetingFilter::All,
            action_filter: ActionStatusFilter::All,
            search_query: String::new(),
            speakers_input,
            selected_model,
            new_action_title: String::new(),
            new_action_owner: String::new(),
            new_action_due: String::new(),
            show_add_action: false,
            palette_open: false,
            palette_query: String::new(),
            palette_focus_pending: false,
            known_done_jobs: std::collections::HashSet::new(),
            update_state: Arc::clone(&update_state),
            model_dl: Arc::new(Mutex::new(ModelDownloadState::Idle)),
            model_dl_cancel: Arc::new(AtomicBool::new(false)),
            toast: None,
        };
        app.refresh_all();
        if let Some(arr) = app.jobs.as_array() {
            for j in arr {
                if j["status"].as_str() == Some("done") {
                    if let Some(id) = j["id"].as_str() {
                        app.known_done_jobs.insert(id.to_string());
                    }
                }
            }
        }
        if !is_fixtures {
            let st = Arc::clone(&update_state);
            std::thread::spawn(move || {
                if let Ok(Some(info)) = updater::check_latest_release() {
                    *st.lock().unwrap() = UpdateState::Available(info);
                }
            });
        }
        app
    }

    fn trigger_update_check(&self) {
        let st = Arc::clone(&self.update_state);
        *st.lock().unwrap() = UpdateState::Checking;
        std::thread::spawn(move || match updater::check_latest_release() {
            Ok(Some(info)) => *st.lock().unwrap() = UpdateState::Available(info),
            Ok(None) => *st.lock().unwrap() = UpdateState::UpToDate,
            Err(_) => *st.lock().unwrap() = UpdateState::Error,
        });
    }

    fn trigger_update_download(&self, info: updater::ReleaseInfo) {
        let st = Arc::clone(&self.update_state);
        let msg = match self.lang {
            Lang::En => format!("Downloading v{}…", info.version),
            Lang::Vi => format!("Đang tải bản v{}…", info.version),
        };
        *st.lock().unwrap() = UpdateState::Downloading(msg);
        std::thread::spawn(move || match updater::download_and_apply_update(&info) {
            Ok(()) => *st.lock().unwrap() = UpdateState::ReadyToRestart,
            Err(_) => *st.lock().unwrap() = UpdateState::Error,
        });
    }

    fn trigger_model_download(&mut self, model_id: String) {
        self.model_dl_cancel.store(false, Ordering::Relaxed);
        let init_msg = match self.lang {
            Lang::En => "Preparing download…".to_string(),
            Lang::Vi => "Đang chuẩn bị tải…".to_string(),
        };
        *self.model_dl.lock().unwrap() = ModelDownloadState::Downloading {
            model_id: model_id.clone(),
            pct: 1,
            msg: init_msg,
        };
        let store = Arc::clone(&self.store);
        let state = Arc::clone(&self.model_dl);
        let cancel = Arc::clone(&self.model_dl_cancel);
        std::thread::spawn(move || {
            let res = store.download_model(&model_id, &cancel, |pct, msg| {
                *state.lock().unwrap() = ModelDownloadState::Downloading {
                    model_id: model_id.clone(),
                    pct,
                    msg: msg.to_string(),
                };
            });
            match res {
                Ok(()) => {
                    store.update_config(&json!({
                        "asr_model": model_id,
                        "asr_configured": true
                    }));
                    *state.lock().unwrap() = ModelDownloadState::Done { model_id };
                }
                Err(e) => {
                    if e == "cancelled" || cancel.load(Ordering::Relaxed) {
                        *state.lock().unwrap() = ModelDownloadState::Idle;
                    } else {
                        *state.lock().unwrap() = ModelDownloadState::Error { model_id, msg: e };
                    }
                }
            }
        });
    }

    fn open_meeting(&mut self, meeting_id: &str) {
        self.store.sync_output_meetings();
        self.meetings = self.store.list_meetings();
        self.selected_meeting_id = Some(meeting_id.to_string());
        self.selected_meeting = self.store.get_meeting(meeting_id);
        self.meeting_filter = MeetingFilter::All;
        self.selected_person = None;
        self.tab = Tab::Meetings;
    }

    fn toggle_dark_mode(&mut self, ctx: &egui::Context) {
        self.dark_mode = !self.dark_mode;
        self.pal = theme::apply_theme(ctx, self.dark_mode);
        self.cfg = self.store.update_config(&json!({"dark_mode": self.dark_mode}));
    }

    fn toggle_lang(&mut self, ctx: &egui::Context) {
        self.lang = self.lang.toggle();
        self.cfg = self.store.update_config(&json!({"language": self.lang.code()}));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.lang.window_title().to_string()));
        self.notify(self.lang.t("Switched to English", "Đã chuyển sang Tiếng Việt"));
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), std::time::Instant::now()));
    }

    fn refresh_all(&mut self) {
        self.cfg = self.store.get_config();
        self.audio = self.store.list_audio();
        self.jobs = self.store.list_jobs();
        self.meetings = self.store.list_meetings();
        self.actions = self.store.list_actions();
        self.clients = mcp_installer::detect_clients();
        if self.selected_meeting_id.is_none() {
            if let Some(first) = self
                .meetings
                .as_array()
                .and_then(|a| a.first())
                .and_then(|m| m["id"].as_str())
            {
                self.selected_meeting_id = Some(first.to_string());
                self.selected_meeting = self.store.get_meeting(first);
            }
        }
    }

    fn all_people(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Some(arr) = self.actions.as_array() {
            for a in arr {
                if let Some(o) = a["owner"].as_str() {
                    if !o.is_empty() && !names.contains(&o.to_string()) {
                        names.push(o.to_string());
                    }
                }
            }
        }
        if let Some(arr) = self.meetings.as_array() {
            for m in arr {
                if let Some(ps) = m["participants"].as_array() {
                    for p in ps {
                        if let Some(s) = p.as_str() {
                            if !s.is_empty() && !names.contains(&s.to_string()) {
                                names.push(s.to_string());
                            }
                        }
                    }
                }
            }
        }
        names.sort();
        names
    }

    fn mcp_url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.port)
    }

    fn exe_path_str(&self) -> String {
        std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "mitx.exe".to_string())
    }

    fn mcp_http_snippet(&self) -> String {
        format!(
            "{{\n  \"mcpServers\": {{\n    \"mitx\": {{\n      \"url\": \"{}\"\n    }}\n  }}\n}}",
            self.mcp_url()
        )
    }

    fn mcp_stdio_snippet(&self) -> String {
        let exe_json = serde_json::to_string(&self.exe_path_str())
            .unwrap_or_else(|_| "\"mitx.exe\"".to_string());
        format!(
            "{{\n  \"mcpServers\": {{\n    \"mitx\": {{\n      \"command\": {exe_json},\n      \"args\": [\"--stdio\"]\n    }}\n  }}\n}}"
        )
    }

    fn mcp_agent_prompt(&self) -> String {
        let guide_path = self.store.hub_dir.join("MCP_AGENT_GUIDE.md");
        format!(
            "Hãy kết nối MCP server \"mitx\" theo file hướng dẫn tại:\n{}\n\nCấu hình STDIO khuyên dùng:\n{}\n\nHoặc HTTP (khi cửa sổ app đang mở):\n{}\n\nSau khi kết nối xong, hãy gọi get_hardware_profile để đọc cấu hình máy và tư vấn model gỡ băng phù hợp.",
            guide_path.display(),
            self.mcp_stdio_snippet(),
            self.mcp_http_snippet()
        )
    }

    fn open_in_explorer(path: &std::path::Path) {
        let target = prepare_explorer_path(path);
        #[cfg(target_os = "windows")]
        {
            if target.is_file() {
                let _ = Command::new("explorer.exe").arg("/select,").arg(&target).spawn();
            } else if target.is_dir() {
                let _ = Command::new("explorer.exe").arg(&target).spawn();
            } else if let Some(parent) = target.parent().filter(|p| p.is_dir()) {
                let _ = Command::new("explorer.exe").arg(parent).spawn();
            }
        }
        #[cfg(target_os = "macos")]
        {
            if target.is_file() {
                let _ = Command::new("open").arg("-R").arg(&target).spawn();
            } else if target.is_dir() {
                let _ = Command::new("open").arg(&target).spawn();
            } else if let Some(parent) = target.parent().filter(|p| p.is_dir()) {
                let _ = Command::new("open").arg(parent).spawn();
            }
        }
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        {
            if target.is_dir() {
                let _ = Command::new("xdg-open").arg(&target).spawn();
            } else if let Some(parent) = target.parent().filter(|p| p.is_dir()) {
                let _ = Command::new("xdg-open").arg(parent).spawn();
            }
        }
    }

    fn page_header(
        ui: &mut egui::Ui,
        pal: &Palette,
        title: &str,
        right: impl FnOnce(&mut egui::Ui),
    ) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(24.0).strong().color(pal.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
        });
        ui.add_space(16.0);
    }

    /// Thẻ gọn "Chuẩn bị họp với [Tên]" — chỉ hiện khi đang lọc theo 1 người cụ thể.
    fn ui_pre_meeting_brief(&mut self, ui: &mut egui::Ui) {
        let Some(person) = self.selected_person.clone() else {
            return;
        };
        let pal = self.pal;
        let acts = self.actions.as_array().cloned().unwrap_or_default();
        let meets = self.meetings.as_array().cloned().unwrap_or_default();

        let my_open: Vec<&Value> = acts
            .iter()
            .filter(|a| a["owner"].as_str() == Some(person.as_str()) && a["status"].as_str() != Some("done"))
            .collect();
        let overdue_cnt = my_open
            .iter()
            .filter(|a| matches!(action_radar(a), Some(RadarAlert::Overdue(_))))
            .count();
        let blocked_cnt = my_open
            .iter()
            .filter(|a| a["status"].as_str() == Some("blocked"))
            .count();
        let latest_decision = meets
            .iter()
            .filter(|m| {
                m["participants"]
                    .as_array()
                    .map_or(false, |ps| ps.iter().any(|p| p.as_str() == Some(person.as_str())))
            })
            .find_map(|m| {
                m["decisions"]
                    .as_array()
                    .and_then(|ds| ds.first())
                    .and_then(|d| d.as_str())
                    .map(String::from)
            });

        let mut clear_filter = false;
        let mut copy_brief = None;
        let lang = self.lang;

        subtle_card(ui, pal.accent_soft, pal.accent_border, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(match lang {
                        Lang::En => format!("Pre-Meeting Brief · {person}"),
                        Lang::Vi => format!("Chuẩn bị họp với {person}"),
                    })
                    .size(14.5)
                    .strong()
                    .color(pal.ink),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, &pal, lang.t("Clear filter", "Bỏ lọc")).clicked() {
                        clear_filter = true;
                    }
                    if primary_button(ui, &pal, lang.t("Copy brief", "Sao chép gợi ý họp")).clicked() {
                        let mut lines = match lang {
                            Lang::En => vec![format!("Pre-meeting brief for next call with {person}:")],
                            Lang::Vi => vec![format!("Chuẩn bị họp tới với {person}:")],
                        };
                        lines.push(match lang {
                            Lang::En => format!("- Open tasks: {} ({} overdue, {} blocked)", my_open.len(), overdue_cnt, blocked_cnt),
                            Lang::Vi => format!("- Việc đang mở: {} ({} quá hạn, {} đang vướng)", my_open.len(), overdue_cnt, blocked_cnt),
                        });
                        for a in &my_open {
                            lines.push(format!("  • {}", a["title"].as_str().unwrap_or("")));
                        }
                        if let Some(d) = &latest_decision {
                            lines.push(match lang {
                                Lang::En => format!("- Latest decision: {d}"),
                                Lang::Vi => format!("- Quyết định gần nhất: {d}"),
                            });
                        }
                        lines.push(
                            lang.t(
                                "Please draft a concise agenda for our next check-in.",
                                "Hãy giúp tôi lên agenda ngắn gọn cho buổi check-in tiếp theo.",
                            )
                            .into(),
                        );
                        copy_brief = Some(lines.join("\n"));
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                pill(
                    ui,
                    &match lang {
                        Lang::En => format!("{} open", my_open.len()),
                        Lang::Vi => format!("{} việc đang mở", my_open.len()),
                    },
                    pal.accent,
                    pal.bg_surface,
                );
                if overdue_cnt > 0 {
                    pill(
                        ui,
                        &match lang {
                            Lang::En => format!("{overdue_cnt} overdue"),
                            Lang::Vi => format!("{overdue_cnt} quá hạn"),
                        },
                        pal.danger,
                        pal.danger_soft,
                    );
                }
                if blocked_cnt > 0 {
                    pill(
                        ui,
                        &match lang {
                            Lang::En => format!("{blocked_cnt} blocked"),
                            Lang::Vi => format!("{blocked_cnt} đang vướng"),
                        },
                        pal.warn,
                        pal.warn_soft,
                    );
                }
            });
            if let Some(dec) = latest_decision {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(match lang {
                            Lang::En => format!("Latest decision: {dec}"),
                            Lang::Vi => format!("Quyết định gần nhất: {dec}"),
                        })
                        .size(12.5)
                        .color(pal.ink_secondary),
                    )
                    .wrap(),
                );
            }
        });
        ui.add_space(14.0);

        if let Some(txt) = copy_brief {
            ui.ctx().copy_text(txt);
            self.notify(match lang {
                Lang::En => format!("Copied pre-meeting brief for {person}"),
                Lang::Vi => format!("Đã sao chép Pre-Meeting Brief cho {person}"),
            });
        }
        if clear_filter {
            self.selected_person = None;
        }
    }

    fn ui_sidebar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let new_audio_cnt = self
            .audio
            .as_array()
            .map(|a| a.iter().filter(|f| f["transcribed"].as_bool() != Some(true)).count())
            .unwrap_or(0);
        let meet_cnt = self.meetings.as_array().map(|a| a.len()).unwrap_or(0);
        let open_act_cnt = self
            .actions
            .as_array()
            .map(|a| a.iter().filter(|x| x["status"].as_str() != Some("done")).count())
            .unwrap_or(0);
        let mcp_connected = self.cfg["mcp_connected"].as_bool().unwrap_or(false);
        let lang = self.lang;
        let mut do_toggle_dark = false;
        let mut do_toggle_lang = false;

        egui::SidePanel::left("nav_sidebar")
            .resizable(false)
            .exact_width(236.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .inner_margin(Margin::symmetric(14, 18)),
            )
            .show(ctx, |ui| {
                // Brand mark
                ui.horizontal(|ui| {
                    crate::icon::draw_brand_mark(ui, 34.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new("MiTx").size(16.0).strong().color(pal.ink));
                        ui.label(
                            RichText::new(format!(
                                "{} · v{}",
                                lang.t("Meeting Hub", "Sổ tay Cuộc họp"),
                                updater::CURRENT_VERSION
                            ))
                            .size(11.0)
                            .color(pal.ink_muted),
                        );
                    });
                });

                ui.add_space(14.0);

                // Spotlight Quick Find button (Ctrl+K)
                let (s_rect, s_resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), egui::Sense::click());
                let p = ui.painter();
                p.rect_filled(
                    s_rect,
                    CornerRadius::same(9),
                    if s_resp.hovered() { pal.bg_surface } else { pal.bg_card },
                );
                p.rect_stroke(
                    s_rect,
                    CornerRadius::same(9),
                    Stroke::new(1.0_f32, pal.border_subtle),
                    egui::StrokeKind::Inside,
                );
                p.text(
                    egui::pos2(s_rect.left() + 12.0, s_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    lang.t("Quick find…", "Tìm nhanh…"),
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    pal.ink_muted,
                );
                p.text(
                    egui::pos2(s_rect.right() - 10.0, s_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    "Ctrl+K",
                    egui::FontId::new(11.0, egui::FontFamily::Monospace),
                    pal.ink_muted,
                );
                if s_resp.clicked() {
                    self.palette_open = true;
                    self.palette_query.clear();
                    self.palette_focus_pending = true;
                }

                ui.add_space(14.0);

                // Navigation
                if nav_item(ui, &pal, lang.t("Meetings", "Cuộc họp"), Some(meet_cnt), self.tab == Tab::Meetings).clicked() {
                    self.tab = Tab::Meetings;
                    self.refresh_all();
                }
                if nav_item(ui, &pal, lang.t("Action Items", "Việc cần làm"), Some(open_act_cnt), self.tab == Tab::Actions).clicked() {
                    self.tab = Tab::Actions;
                    self.refresh_all();
                }
                if nav_item(ui, &pal, lang.t("Transcribe", "Gỡ băng mới"), Some(new_audio_cnt), self.tab == Tab::Queue).clicked() {
                    self.tab = Tab::Queue;
                    self.refresh_all();
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                if nav_item(ui, &pal, lang.t("Setup & AI", "Cài đặt & AI"), None, self.tab == Tab::Onboarding).clicked() {
                    self.tab = Tab::Onboarding;
                    self.clients = mcp_installer::detect_clients();
                }

                // Bottom area
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        let mode_lbl = if self.dark_mode {
                            lang.t("Light", "Sáng")
                        } else {
                            lang.t("Dark", "Tối")
                        };
                        if secondary_button(ui, &pal, mode_lbl).clicked() {
                            do_toggle_dark = true;
                        }
                        if secondary_button(ui, &pal, lang.t("VI", "EN")).clicked() {
                            do_toggle_lang = true;
                        }
                        if secondary_button(ui, &pal, lang.t("Sync", "Làm mới")).clicked() {
                            self.refresh_all();
                            self.notify(lang.t("Refreshed", "Đã làm mới dữ liệu"));
                        }
                    });
                    ui.add_space(8.0);

                    // MCP status pill
                    let (fg, bg, lbl) = if mcp_connected {
                        (pal.ok, pal.ok_soft, lang.t("AI Connected", "Trợ lý AI đã nối"))
                    } else {
                        (pal.warn, pal.warn_soft, lang.t("AI Not Connected", "Chưa nối trợ lý AI"))
                    };
                    pill(ui, lbl, fg, bg);

                    if self.store.base_dir.to_string_lossy().contains("fixtures") {
                        ui.add_space(4.0);
                        pill(ui, lang.t("Demo Data", "Dữ liệu mẫu"), pal.warn, pal.warn_soft);
                    }

                    let avail_ver = {
                        let guard = self.update_state.lock().unwrap();
                        if let UpdateState::Available(ref info) = *guard {
                            Some(info.version.clone())
                        } else {
                            None
                        }
                    };
                    if let Some(ver) = avail_ver {
                        ui.add_space(4.0);
                        let lbl = match lang {
                            Lang::En => format!("Update v{ver}"),
                            Lang::Vi => format!("Cập nhật v{ver}"),
                        };
                        if clickable_pill(ui, &lbl, pal.ink_on_accent, pal.accent).clicked() {
                            self.tab = Tab::Onboarding;
                        }
                    }
                });
            });

        if do_toggle_dark {
            self.toggle_dark_mode(ctx);
        }
        if do_toggle_lang {
            self.toggle_lang(ctx);
        }
    }

    fn ui_onboarding(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let lang = self.lang;
        let mut do_rescan = false;
        let mut do_check_update = false;
        Self::page_header(ui, &pal, lang.t("Setup & AI Connection", "Cài đặt & Kết nối AI"), |ui| {
            if secondary_button(ui, &pal, lang.t("Rescan PC", "Kiểm tra lại máy")).clicked() {
                do_rescan = true;
            }
            if secondary_button(ui, &pal, lang.t("Check updates", "Kiểm tra bản mới")).clicked() {
                do_check_update = true;
            }
        });
        if do_rescan {
            self.hw = self.store.scan_hardware_now();
            self.notify(lang.t("Hardware rescanned", "Đã quét lại phần cứng"));
        }
        if do_check_update {
            self.trigger_update_check();
        }

        let upd_snapshot = self.update_state.lock().unwrap().clone();
        let mut start_download: Option<updater::ReleaseInfo> = None;
        let mut open_release_url: Option<String> = None;
        match upd_snapshot {
            UpdateState::Idle => {}
            UpdateState::Checking => {
                subtle_card(ui, pal.bg_subtle, pal.border_subtle, |ui| {
                    ui.label(
                        RichText::new(lang.t(
                            "Checking GitHub Releases for updates…",
                            "Đang kiểm tra phiên bản mới trên GitHub…",
                        ))
                        .size(13.0)
                        .color(pal.ink_secondary),
                    );
                });
                ui.add_space(12.0);
            }
            UpdateState::UpToDate => {
                subtle_card(ui, pal.ok_soft, pal.border_subtle, |ui| {
                    ui.label(
                        RichText::new(match lang {
                            Lang::En => format!("You're on the latest version (v{}).", updater::CURRENT_VERSION),
                            Lang::Vi => format!("Bạn đang dùng phiên bản mới nhất (v{}).", updater::CURRENT_VERSION),
                        })
                        .size(13.0)
                        .strong()
                        .color(pal.ok),
                    );
                });
                ui.add_space(12.0);
            }
            UpdateState::Available(info) => {
                subtle_card(ui, pal.accent_soft, pal.accent_border, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(match lang {
                                Lang::En => format!(
                                    "New version v{} is available (current: v{})",
                                    info.version,
                                    updater::CURRENT_VERSION
                                ),
                                Lang::Vi => format!(
                                    "Đã có bản mới v{} (hiện tại: v{})",
                                    info.version,
                                    updater::CURRENT_VERSION
                                ),
                            })
                            .size(13.5)
                            .strong()
                            .color(pal.ink),
                        );
                        if info.zip_url.is_some()
                            && primary_button(
                                ui,
                                &pal,
                                lang.t("Update & Restart", "Cập nhật & Khởi động lại"),
                            )
                            .clicked()
                        {
                            start_download = Some(info.clone());
                        }
                        if secondary_button(ui, &pal, lang.t("Release notes", "Xem thay đổi")).clicked() {
                            open_release_url = Some(info.html_url.clone());
                        }
                    });
                });
                ui.add_space(12.0);
            }
            UpdateState::Downloading(msg) => {
                subtle_card(ui, pal.accent_soft, pal.accent_border, |ui| {
                    ui.label(RichText::new(msg).size(13.0).strong().color(pal.accent));
                });
                ui.add_space(12.0);
            }
            UpdateState::ReadyToRestart => {
                subtle_card(ui, pal.ok_soft, pal.border_subtle, |ui| {
                    ui.label(
                        RichText::new(lang.t(
                            "Update ready — restarting MiTx…",
                            "Bản cập nhật đã sẵn sàng — đang khởi động lại MiTx…",
                        ))
                        .size(13.0)
                        .strong()
                        .color(pal.ok),
                    );
                });
                ui.add_space(12.0);
            }
            UpdateState::Error => {
                subtle_card(ui, pal.danger_soft, pal.border_subtle, |ui| {
                    ui.label(
                        RichText::new(lang.t(
                            "Could not check or download updates. Please verify your internet connection.",
                            "Chưa kiểm tra hoặc tải được bản cập nhật. Hãy kiểm tra kết nối mạng.",
                        ))
                        .size(13.0)
                        .color(pal.danger),
                    );
                });
                ui.add_space(12.0);
            }
        }
        if let Some(info) = start_download {
            self.trigger_update_download(info);
        }
        if let Some(url) = open_release_url {
            updater::open_url_in_browser(&url);
        }

        let mcp_connected = self.cfg["mcp_connected"].as_bool().unwrap_or(false);
        let asr_done = self.cfg["asr_configured"].as_bool().unwrap_or(false);
        let is_compact = ui.available_width() < 700.0;

        let mut install_target: Option<std::path::PathBuf> = None;
        let mut do_self_test = false;
        let mut start_model_dl: Option<String> = None;
        let mut cancel_model_dl = false;
        let dl_snapshot = self.model_dl.lock().unwrap().clone();

        let step1 = |app: &mut Self,
                     ui: &mut egui::Ui,
                     start_dl: &mut Option<String>,
                     cancel_dl: &mut bool| {
            surface_card(ui, &pal, |ui| {
                ui.horizontal(|ui| {
                    pill(ui, lang.t("Step 1", "Bước 1"), pal.ink_secondary, pal.bg_subtle);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        pill(ui, lang.t("Ready", "Sẵn sàng"), pal.ok, pal.ok_soft);
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new(lang.t("Hardware", "Cấu hình máy")).size(16.0).strong().color(pal.ink));
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                kv_row(ui, &pal, lang.t("OS", "Hệ điều hành"), app.hw["os"].as_str().unwrap_or("—"));
                kv_row(
                    ui,
                    &pal,
                    "CPU",
                    &match lang {
                        Lang::En => format!("{} threads", app.hw["cpu_cores"]),
                        Lang::Vi => format!("{} luồng", app.hw["cpu_cores"]),
                    },
                );
                kv_row(ui, &pal, "RAM", &format!("{} GB", app.hw["ram_gb"]));
                let gpu = app.hw["gpu_name"]
                    .as_str()
                    .map(|g| format!("{g} ({} GB)", app.hw["vram_gb"]))
                    .unwrap_or_else(|| "CPU-only".into());
                kv_row(ui, &pal, lang.t("Graphics", "Card đồ họa"), &gpu);
                kv_row(
                    ui,
                    &pal,
                    lang.t("Audio", "Âm thanh"),
                    if app.hw["ffmpeg_available"].as_bool().unwrap_or(false) {
                        lang.t("FFmpeg ready", "FFmpeg sẵn sàng")
                    } else {
                        lang.t("FFmpeg missing", "Thiếu FFmpeg")
                    },
                );
                ui.add_space(8.0);
                subtle_card(ui, pal.accent_soft, pal.accent_border, |ui| {
                    ui.label(RichText::new(lang.t("Recommended", "Khuyên dùng")).size(11.5).strong().color(pal.accent));
                    let rec = app.hw["recommended_model"].as_str().unwrap_or("tinyasr-vi-int4").to_string();
                    ui.add(egui::Label::new(RichText::new(friendly_model_name(&rec, lang)).size(13.0).strong().color(pal.ink)).wrap());
                    ui.add_space(6.0);
                    match &dl_snapshot {
                        ModelDownloadState::Downloading { model_id, pct, msg } if model_id == &rec => {
                            ui.add(
                                egui::ProgressBar::new((*pct as f32 / 100.0_f32).clamp(0.0_f32, 1.0_f32))
                                    .show_percentage()
                                    .animate(true),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(msg).size(11.5).color(pal.ink_secondary))
                                        .wrap(),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if secondary_button(ui, &pal, lang.t("Cancel", "Hủy")).clicked() {
                                        *cancel_dl = true;
                                    }
                                });
                            });
                        }
                        ModelDownloadState::Error { model_id, msg } if model_id == &rec => {
                            ui.add(
                                egui::Label::new(RichText::new(msg).size(11.5).color(pal.danger))
                                    .wrap(),
                            );
                            ui.add_space(4.0);
                            let retry_label = match lang {
                                Lang::En => format!("Retry ({})", model_size_hint(&rec)),
                                Lang::Vi => format!("Thử lại ({})", model_size_hint(&rec)),
                            };
                            if primary_button(ui, &pal, &retry_label).clicked() {
                                *start_dl = Some(rec.clone());
                            }
                        }
                        _ if app.store.is_model_ready(&rec) => {
                            pill(
                                ui,
                                lang.t("Model ready · Offline", "Đã tải · Sẵn sàng offline"),
                                pal.ok,
                                pal.ok_soft,
                            );
                        }
                        _ => {
                            let dl_label = match lang {
                                Lang::En => format!("Download model ({})", model_size_hint(&rec)),
                                Lang::Vi => format!("Tải model ngay ({})", model_size_hint(&rec)),
                            };
                            if primary_button(ui, &pal, &dl_label).clicked() {
                                *start_dl = Some(rec.clone());
                            }
                        }
                    }
                });
            });
        };

        let mut step2 = |app: &mut Self, ui: &mut egui::Ui| {
            surface_card(ui, &pal, |ui| {
                ui.horizontal(|ui| {
                    pill(ui, lang.t("Step 2", "Bước 2"), pal.ink_secondary, pal.bg_subtle);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if mcp_connected {
                            pill(ui, lang.t("Connected", "Đã nối"), pal.ok, pal.ok_soft);
                        } else {
                            pill(ui, lang.t("Waiting", "Chờ nối"), pal.warn, pal.warn_soft);
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new(lang.t("Connect AI Assistant (MCP)", "Kết nối trợ lý AI (MCP)")).size(16.0).strong().color(pal.ink));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(lang.t("1. Auto-connect an installed AI app", "1. Tự kết nối với AI đang cài trên máy"))
                        .size(12.5)
                        .strong()
                        .color(pal.ink_secondary),
                );
                ui.add_space(4.0);

                // Auto-install list
                for c in &app.clients {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(c.name).size(13.0).strong().color(pal.ink));
                        ui.add_space(8.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if c.already_configured {
                                pill(ui, lang.t("Installed", "Đã gắn"), pal.ok, pal.ok_soft);
                            } else if secondary_button(ui, &pal, lang.t("Auto-install", "Gắn tự động")).clicked() {
                                install_target = Some(c.config_path.clone());
                            }
                            if !c.detected && !c.already_configured {
                                ui.add_space(8.0);
                                ui.label(RichText::new(lang.t("Not found", "Chưa cài")).size(11.5).color(pal.ink_muted));
                            }
                        });
                    });
                    ui.add_space(4.0);
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    RichText::new(lang.t("2. Or copy prompt for any AI client", "2. Hoặc copy gửi cho AI tự kết nối"))
                        .size(12.5)
                        .strong()
                        .color(pal.ink_secondary),
                );
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, &pal, lang.t("Test connection", "Kiểm tra kết nối")).clicked() {
                        do_self_test = true;
                    }
                    if secondary_button(ui, &pal, lang.t("Copy for AI", "Copy để AI tự kết nối")).clicked() {
                        ui.ctx().copy_text(app.mcp_agent_prompt());
                        app.notify(lang.t(
                            "Copied — paste into your AI assistant chat",
                            "Đã copy — chỉ cần dán vào khung chat của AI",
                        ));
                    }
                });
            });
        };

        let step3 = |app: &mut Self,
                     ui: &mut egui::Ui,
                     start_dl: &mut Option<String>,
                     cancel_dl: &mut bool| {
            surface_card(ui, &pal, |ui| {
                ui.horizontal(|ui| {
                    pill(ui, lang.t("Step 3", "Bước 3"), pal.ink_secondary, pal.bg_subtle);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if asr_done {
                            pill(ui, lang.t("Saved", "Đã lưu"), pal.ok, pal.ok_soft);
                        } else {
                            pill(ui, lang.t("Ready", "Sẵn sàng"), pal.accent, pal.accent_soft);
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new(lang.t("Engine & Speakers", "Model & Người họp")).size(16.0).strong().color(pal.ink));
                ui.add_space(6.0);

                let wide_step3 = ui.available_width() >= 560.0;
                let draw_model = |app: &mut Self,
                                  ui: &mut egui::Ui,
                                  start_dl: &mut Option<String>,
                                  cancel_dl: &mut bool| {
                    ui.label(RichText::new(lang.t("Recognition engine", "Chế độ nhận dạng")).size(12.5).color(pal.ink_secondary));
                    egui::ComboBox::from_id_salt("asr_model_box")
                        .selected_text(friendly_model_name(&app.selected_model, lang))
                        .width(ui.available_width().min(360.0))
                        .show_ui(ui, |ui| {
                            if let Some(arr) = app.hw["available_models"].as_array() {
                                for m in arr {
                                    let id = m["id"].as_str().unwrap_or("");
                                    ui.selectable_value(&mut app.selected_model, id.to_string(), friendly_model_name(id, lang));
                                }
                            }
                        });
                    ui.add_space(6.0);
                    let cur_model = app.selected_model.clone();
                    match &dl_snapshot {
                        ModelDownloadState::Downloading { model_id, pct, msg } if model_id == &cur_model => {
                            ui.add(
                                egui::ProgressBar::new((*pct as f32 / 100.0_f32).clamp(0.0_f32, 1.0_f32))
                                    .desired_width(ui.available_width().min(360.0))
                                    .show_percentage()
                                    .animate(true),
                            );
                            ui.horizontal(|ui| {
                                ui.add(egui::Label::new(RichText::new(msg).size(11.5).color(pal.ink_secondary)).wrap());
                                if secondary_button(ui, &pal, lang.t("Cancel", "Hủy")).clicked() {
                                    *cancel_dl = true;
                                }
                            });
                        }
                        ModelDownloadState::Error { model_id, msg } if model_id == &cur_model => {
                            ui.add(egui::Label::new(RichText::new(msg).size(11.5).color(pal.danger)).wrap());
                            let retry_label = match lang {
                                Lang::En => format!("Retry ({})", model_size_hint(&cur_model)),
                                Lang::Vi => format!("Thử lại ({})", model_size_hint(&cur_model)),
                            };
                            if secondary_button(ui, &pal, &retry_label).clicked() {
                                *start_dl = Some(cur_model);
                            }
                        }
                        _ if app.store.is_model_ready(&cur_model) => {
                            pill(ui, lang.t("Ready offline", "Đã sẵn sàng offline"), pal.ok, pal.ok_soft);
                        }
                        _ => {
                            let dl_label = match lang {
                                Lang::En => format!("Download model ({})", model_size_hint(&cur_model)),
                                Lang::Vi => format!("Tải model ({})", model_size_hint(&cur_model)),
                            };
                            if secondary_button(ui, &pal, &dl_label).clicked() {
                                *start_dl = Some(cur_model);
                            }
                        }
                    }
                };
                let draw_speakers = |app: &mut Self, ui: &mut egui::Ui| {
                    ui.label(RichText::new(lang.t("Frequent speakers (comma-separated)", "Người hay họp (cách bằng dấu phẩy)")).size(12.5).color(pal.ink_secondary));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.speakers_input)
                            .desired_width(ui.available_width().min(360.0))
                            .hint_text(lang.t("Alex, Sam", "Minh Anh, Hoàng Nam")),
                    );
                };

                if wide_step3 {
                    ui.columns(2, |cols| {
                        draw_model(app, &mut cols[0], start_dl, cancel_dl);
                        draw_speakers(app, &mut cols[1]);
                    });
                } else {
                    draw_model(app, ui, start_dl, cancel_dl);
                    ui.add_space(8.0);
                    draw_speakers(app, ui);
                }

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, &pal, lang.t("Save settings", "Lưu thiết lập")).clicked() {
                        let speakers: Vec<String> = app
                            .speakers_input
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        app.cfg = app.store.update_config(&json!({
                            "asr_model": app.selected_model,
                            "speakers": speakers,
                            "asr_configured": true
                        }));
                        app.notify(lang.t("Settings saved", "Đã lưu cấu hình gỡ băng"));
                    }
                });
            });
        };

        if is_compact {
            step1(self, ui, &mut start_model_dl, &mut cancel_model_dl);
            ui.add_space(12.0);
            step2(self, ui);
            ui.add_space(12.0);
            step3(self, ui, &mut start_model_dl, &mut cancel_model_dl);
        } else {
            ui.columns(2, |cols| {
                step1(self, &mut cols[0], &mut start_model_dl, &mut cancel_model_dl);
                step2(self, &mut cols[1]);
            });
            ui.add_space(14.0);
            step3(self, ui, &mut start_model_dl, &mut cancel_model_dl);
        }

        if let Some(cfg_path) = install_target {
            match mcp_installer::install_mcp_for_client(&cfg_path, &self.exe_path_str()) {
                Ok(msg) => {
                    self.clients = mcp_installer::detect_clients();
                    self.notify(msg);
                }
                Err(e) => self.notify(e),
            }
        }
        if do_self_test {
            match mcp_installer::self_test_mcp(self.port) {
                Ok(msg) => self.notify(msg),
                Err(e) => self.notify(e),
            }
        }
        if cancel_model_dl {
            self.model_dl_cancel.store(true, Ordering::Relaxed);
        }
        if let Some(mid) = start_model_dl {
            self.trigger_model_download(mid);
        }
    }

    fn ui_queue(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let lang = self.lang;
        let mut do_refresh = false;
        let mut do_open_input = false;
        Self::page_header(ui, &pal, lang.t("Transcribe", "Gỡ băng mới"), |ui| {
            if secondary_button(ui, &pal, lang.t("Refresh", "Làm mới")).clicked() {
                do_refresh = true;
            }
            if primary_button(ui, &pal, lang.t("Open Input Folder", "Mở thư mục Input")).clicked() {
                do_open_input = true;
            }
        });
        if do_refresh {
            self.refresh_all();
        }
        if do_open_input {
            let _ = std::fs::create_dir_all(&self.store.input_dir);
            Self::open_in_explorer(&self.store.input_dir);
            self.notify(lang.t("Opened Input folder", "Đã mở thư mục Input"));
        }

        let audio_arr = self.audio.as_array().cloned().unwrap_or_default();
        let jobs_arr = self.jobs.as_array().cloned().unwrap_or_default();
        let transcribed_cnt = audio_arr.iter().filter(|f| f["transcribed"].as_bool() == Some(true)).count();
        let running_cnt = jobs_arr
            .iter()
            .filter(|j| matches!(j["status"].as_str(), Some("queued" | "running")))
            .count();

        ui.columns(3, |cols| {
            metric_tile(&mut cols[0], &pal, lang.t("Recordings", "Bản ghi âm"), &audio_arr.len().to_string(), "m4a · mp3 · wav", pal.ink);
            metric_tile(&mut cols[1], &pal, lang.t("Transcribed", "Đã gỡ băng"), &transcribed_cnt.to_string(), lang.t("Ready to read", "Sẵn sàng đọc"), pal.ok);
            metric_tile(&mut cols[2], &pal, lang.t("In Progress", "Đang xử lý"), &running_cnt.to_string(), lang.t("Drag & drop to add", "Kéo-thả để thêm nhanh"), pal.accent);
        });
        ui.add_space(16.0);

        let mut to_start: Option<String> = None;
        let mut to_cancel: Option<String> = None;
        let mut to_open_meeting: Option<String> = None;
        let mut to_copy_text: Option<(String, String)> = None;
        let mut to_open_file: Option<std::path::PathBuf> = None;
        let mut do_cancel_all = false;
        let mut do_clear_jobs = false;
        let queue_compact = ui.available_width() < 660.0;
        let has_active = running_cnt > 0;
        let has_finished = jobs_arr
            .iter()
            .any(|j| !matches!(j["status"].as_str(), Some("queued" | "running")));
        let draw_input_card =
            |ui: &mut egui::Ui, to_start: &mut Option<String>, to_open_meeting: &mut Option<String>| {
                surface_card(ui, &pal, |ui| {
                    ui.label(RichText::new(lang.t("Input Folder", "Thư mục Input")).size(15.5).strong().color(pal.ink));
                    ui.add_space(8.0);
                    if audio_arr.is_empty() {
                        subtle_card(ui, pal.bg_subtle, pal.border_subtle, |ui| {
                            ui.label(RichText::new(lang.t("Drop audio files anywhere on this window", "Kéo thả file ghi âm vào bất kỳ đâu trên cửa sổ")).strong().color(pal.ink));
                            ui.label(RichText::new(lang.t("MiTx copies files safely into Input/ and starts transcribing right away.", "Ứng dụng sẽ tự chép vào Input và bắt đầu gỡ băng ngay.")).size(12.5).color(pal.ink_secondary));
                        });
                    }
                    for f in &audio_arr {
                        let name = f["name"].as_str().unwrap_or("");
                        let size = f["size_mb"].as_f64().unwrap_or(0.0);
                        let done = f["transcribed"].as_bool().unwrap_or(false);
                        let mid = f["meeting_id"].as_str().map(String::from);
                        ui.separator();
                        ui.add_space(4.0);
                        let row_w = ui.available_width();
                        let name_w = if done {
                            (row_w - 208.0).max(100.0)
                        } else {
                            (row_w - 156.0).max(110.0)
                        };
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(Vec2::new(name_w, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(name).strong().color(pal.ink))
                                        .truncate(),
                                )
                                .on_hover_text(name);
                                ui.label(RichText::new(format!("{size:.1} MB")).size(12.0).color(pal.ink_muted));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if secondary_button(ui, &pal, if done { lang.t("Re-run", "Gỡ lại") } else { lang.t("Transcribe", "Gỡ băng") }).clicked() {
                                    *to_start = Some(name.to_string());
                                }
                                if done {
                                    if let Some(m) = mid {
                                        if clickable_pill(ui, lang.t("View", "Xem"), pal.accent, pal.accent_soft)
                                            .on_hover_text(lang.t("Open transcript", "Mở biên bản cuộc họp này"))
                                            .clicked()
                                        {
                                            *to_open_meeting = Some(m);
                                        }
                                    }
                                    pill(ui, lang.t("Done", "Xong"), pal.ok, pal.ok_soft);
                                } else {
                                    pill(ui, lang.t("New", "Mới"), pal.accent, pal.accent_soft);
                                }
                            });
                        });
                        ui.add_space(4.0);
                    }
                });
            };
        let draw_jobs_card =
            |ui: &mut egui::Ui,
             to_cancel: &mut Option<String>,
             to_open_meeting: &mut Option<String>,
             to_copy_text: &mut Option<(String, String)>,
             to_open_file: &mut Option<std::path::PathBuf>,
             do_cancel_all: &mut bool,
             do_clear_jobs: &mut bool| {
                surface_card(ui, &pal, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lang.t("Progress", "Tiến độ")).size(15.5).strong().color(pal.ink));
                        if has_finished || has_active {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if has_finished && secondary_button(ui, &pal, lang.t("Clear history", "Dọn lịch sử")).clicked() {
                                    *do_clear_jobs = true;
                                }
                                if has_active {
                                    if has_finished {
                                        ui.add_space(6.0);
                                    }
                                    if clickable_pill(ui, lang.t("Stop all", "Dừng tất cả"), pal.danger, pal.danger_soft)
                                        .on_hover_text(lang.t("Stop active or stuck jobs to free the queue", "Tạm dừng các lượt đang chạy hoặc bị kẹt để giải phóng hàng chờ"))
                                        .clicked()
                                    {
                                        *do_cancel_all = true;
                                    }
                                }
                            });
                        }
                    });
                    ui.add_space(8.0);
                    if jobs_arr.is_empty() {
                        ui.label(RichText::new(lang.t("No transcription jobs yet.", "Chưa có lượt gỡ băng nào.")).color(pal.ink_muted));
                    }
                    for j in &jobs_arr {
                        let jid = j["id"].as_str().unwrap_or("");
                        let name = j["file_name"].as_str().unwrap_or("");
                        let status = j["status"].as_str().unwrap_or("");
                        let prog = j["progress"].as_u64().unwrap_or(0) as usize;
                        let raw_msg = j["message"].as_str().unwrap_or("");
                        let model = j["model"].as_str().unwrap_or("");
                        let is_active = matches!(status, "queued" | "running");
                        let msg = if status == "error" {
                            crate::storage::friendly_job_error(raw_msg)
                        } else {
                            raw_msg.to_string()
                        };
                        ui.separator();
                        ui.add_space(6.0);
                        let jrow_w = ui.available_width();
                        let jname_w = if is_active {
                            (jrow_w - 168.0).max(100.0)
                        } else {
                            (jrow_w - 104.0).max(110.0)
                        };
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(Vec2::new(jname_w, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(name).strong().color(pal.ink))
                                        .truncate(),
                                )
                                .on_hover_text(name);
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                status_pill_lang(ui, &pal, status, lang);
                                if is_active {
                                    ui.add_space(6.0);
                                    if clickable_pill(ui, lang.t("Stop", "Dừng"), pal.danger, pal.danger_soft)
                                        .on_hover_text(lang.t("Stop this job", "Tạm dừng lượt gỡ băng này"))
                                        .clicked()
                                    {
                                        *to_cancel = Some(jid.to_string());
                                    }
                                }
                            });
                        });
                        let bar_color = match status {
                            "done" => pal.ok,
                            "error" => pal.danger,
                            _ => pal.accent,
                        };
                        if status == "error" {
                            ui.add(egui::Label::new(RichText::new(msg).size(12.5).color(pal.danger)).wrap());
                            ui.add_space(4.0);
                        } else if status == "cancelled" {
                            ui.add(egui::Label::new(RichText::new(msg).size(12.5).color(pal.ink_muted)).wrap());
                            ui.add_space(4.0);
                        } else {
                            bar_row(ui, &pal, &msg, &format!("{prog}%"), (prog as f32) / 100.0, bar_color);
                        }
                        ui.label(RichText::new(friendly_model_name(model, lang)).size(11.5).color(pal.ink_muted));
                        if status == "done" {
                            let linked = j["meeting_id"]
                                .as_str()
                                .map(String::from)
                                .zip(j["output_file"].as_str().map(String::from))
                                .or_else(|| self.store.find_meeting_for_audio(name));
                            if let Some((mid, rel_out)) = linked {
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    if clickable_pill(ui, lang.t("Read Transcript →", "Xem biên bản →"), pal.ink_on_accent, pal.accent).clicked() {
                                        *to_open_meeting = Some(mid.clone());
                                    }
                                    if clickable_pill(ui, lang.t("Copy Text", "Copy nội dung"), pal.ink, pal.bg_subtle).clicked() {
                                        let full = self.store.base_dir.join(&rel_out);
                                        if let Ok(text) = std::fs::read_to_string(&full) {
                                            *to_copy_text = Some((
                                                text,
                                                lang.t("Copied full transcript", "Đã copy toàn bộ biên bản").to_string(),
                                            ));
                                        }
                                    }
                                    if clickable_pill(ui, lang.t("Summarize with AI", "Nhờ AI tóm tắt"), pal.accent, pal.accent_soft).clicked() {
                                        *to_copy_text = Some((
                                            ai_summarize_prompt(&mid, name, lang),
                                            lang.t(
                                                "Copied — paste into your AI assistant chat",
                                                "Đã copy — dán vào khung chat AI để tóm tắt ngay",
                                            )
                                            .to_string(),
                                        ));
                                    }
                                    if clickable_pill(ui, lang.t("Open File", "Mở file"), pal.ink_secondary, pal.bg_subtle).clicked() {
                                        *to_open_file = Some(self.store.base_dir.join(&rel_out));
                                    }
                                });
                            }
                        }
                        ui.add_space(4.0);
                    }
                });
            };
        if queue_compact {
            draw_input_card(ui, &mut to_start, &mut to_open_meeting);
            ui.add_space(12.0);
            draw_jobs_card(
                ui,
                &mut to_cancel,
                &mut to_open_meeting,
                &mut to_copy_text,
                &mut to_open_file,
                &mut do_cancel_all,
                &mut do_clear_jobs,
            );
        } else {
            ui.columns(2, |cols| {
                draw_input_card(&mut cols[0], &mut to_start, &mut to_open_meeting);
                draw_jobs_card(
                    &mut cols[1],
                    &mut to_cancel,
                    &mut to_open_meeting,
                    &mut to_copy_text,
                    &mut to_open_file,
                    &mut do_cancel_all,
                    &mut do_clear_jobs,
                );
            });
        }

        if let Some(mid) = to_open_meeting {
            self.open_meeting(&mid);
        }
        if let Some((text, msg)) = to_copy_text {
            ui.ctx().copy_text(text);
            self.notify(msg);
        }
        if let Some(path) = to_open_file {
            Self::open_in_explorer(&path);
        }

        if let Some(jid) = to_cancel {
            self.store.cancel_job(&jid);
            self.jobs = self.store.list_jobs();
            self.notify(lang.t("Job stopped", "Đã tạm dừng lượt gỡ băng"));
        }
        if do_cancel_all {
            let n = self.store.cancel_all_active_jobs();
            self.jobs = self.store.list_jobs();
            self.notify(match lang {
                Lang::En => format!("Stopped {n} job(s) to free the queue"),
                Lang::Vi => format!("Đã dừng {n} lượt để giải phóng hàng chờ"),
            });
        }
        if do_clear_jobs {
            self.store.clear_finished_jobs();
            self.jobs = self.store.list_jobs();
            self.notify(lang.t("Cleared finished job history", "Đã dọn lịch sử các lượt đã xong/lỗi"));
        }
        if let Some(fname) = to_start {
            match self.store.enqueue_job(&fname) {
                Ok(_) => {
                    self.notify(match lang {
                        Lang::En => format!("Transcribing {fname}"),
                        Lang::Vi => format!("Đang gỡ băng {fname}"),
                    });
                    self.jobs = self.store.list_jobs();
                }
                Err(e) => self.notify(e),
            }
        }
    }

    fn ui_meetings(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let lang = self.lang;
        Self::page_header(ui, &pal, lang.t("Meetings", "Cuộc họp"), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .desired_width(240.0)
                    .hint_text(lang.t("Search transcripts…", "Tìm xuyên biên bản…")),
            );
        });

        self.ui_pre_meeting_brief(ui);

        ui.horizontal_wrapped(|ui| {
            segmented_control(
                ui,
                &pal,
                &[
                    (MeetingFilter::All, lang.t("All", "Tất cả")),
                    (MeetingFilter::Analyzed, lang.t("Summarized", "Đã tóm tắt")),
                    (MeetingFilter::Pending, lang.t("Pending", "Chưa tóm tắt")),
                ],
                &mut self.meeting_filter,
            );
        });
        ui.add_space(14.0);

        let q = self.search_query.trim().to_lowercase();
        let meetings_arr = self.meetings.as_array().cloned().unwrap_or_default();
        let mut clicked_id: Option<String> = None;
        let mut clicked_person: Option<String> = None;
        let mut copy_summary: Option<String> = None;
        let mut open_transcript: Option<std::path::PathBuf> = None;

        let avail = ui.available_width();
        let left_w = (avail * 0.34).clamp(220.0, 330.0);
        let right_w = (avail - left_w - 16.0).max(280.0);

        ui.horizontal_top(|ui| {
            // Left list
            ui.allocate_ui_with_layout(Vec2::new(left_w, ui.available_height()), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                egui::ScrollArea::vertical().id_salt("meeting_list_scroll").show(ui, |ui| {
                    for m in &meetings_arr {
                        let analyzed = m["analysis_status"].as_str() == Some("analyzed");
                        if self.meeting_filter == MeetingFilter::Analyzed && !analyzed {
                            continue;
                        }
                        if self.meeting_filter == MeetingFilter::Pending && analyzed {
                            continue;
                        }
                        if let Some(person) = &self.selected_person {
                            let has_person = m["participants"]
                                .as_array()
                                .map_or(false, |ps| ps.iter().any(|p| p.as_str() == Some(person.as_str())));
                            if !has_person {
                                continue;
                            }
                        }
                        let snippet = if !q.is_empty() {
                            self.store.search_transcript_snippet(m, &q)
                        } else {
                            None
                        };
                        if !q.is_empty() && snippet.is_none() && !m.to_string().to_lowercase().contains(&q) {
                            continue;
                        }

                        let id = m["id"].as_str().unwrap_or("");
                        let title = m["title"].as_str().unwrap_or(id);
                        let date = m["date"].as_str().unwrap_or("");
                        let parts = m["participants"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "))
                            .unwrap_or_default();
                        let selected = self.selected_meeting_id.as_deref() == Some(id);

                        let border = if selected { pal.accent } else { pal.border_subtle };
                        let fill = if selected { pal.accent_soft } else { pal.bg_card };
                        let resp = egui::Frame::new()
                            .fill(fill)
                            .stroke(Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(date).size(11.5).monospace().color(pal.ink_muted));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if analyzed {
                                            pill(ui, "AI", pal.ok, pal.ok_soft);
                                        } else {
                                            pill(ui, lang.t("Raw", "Gốc"), pal.warn, pal.warn_soft);
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                ui.add(egui::Label::new(RichText::new(title).size(14.0).strong().color(pal.ink)).wrap());
                                if !parts.is_empty() {
                                    ui.label(RichText::new(parts).size(12.0).color(pal.ink_secondary));
                                }
                                if let Some(sn) = snippet {
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(RichText::new(sn).size(12.0).italics().color(pal.accent))
                                            .wrap(),
                                    );
                                }
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            clicked_id = Some(id.to_string());
                        }
                        ui.add_space(8.0);
                    }
                });
            });

            ui.add_space(16.0);

            // Right detail
            ui.allocate_ui_with_layout(Vec2::new(right_w, ui.available_height()), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                egui::ScrollArea::vertical().id_salt("meeting_detail_scroll").show(ui, |ui| {
                    if let Some(m) = &self.selected_meeting {
                        surface_card(ui, &pal, |ui| {
                            ui.add(egui::Label::new(RichText::new(m["title"].as_str().unwrap_or("")).size(19.0).strong().color(pal.ink)).wrap());
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(m["date"].as_str().unwrap_or("")).size(12.5).color(pal.ink_muted));
                                if let Some(ps) = m["participants"].as_array() {
                                    for p in ps {
                                        if let Some(name) = p.as_str() {
                                            if clickable_pill(ui, name, pal.speaker_a_fg, pal.speaker_a_bg).clicked() {
                                                clicked_person = Some(name.to_string());
                                            }
                                        }
                                    }
                                }
                                if m["analysis_status"].as_str() == Some("analyzed") {
                                    if secondary_button(ui, &pal, lang.t("Copy summary", "Sao chép tóm tắt")).clicked() {
                                        let mut out = format!("{}\n\n{}\n", m["title"].as_str().unwrap_or(""), m["summary"].as_str().unwrap_or(""));
                                        if let Some(decs) = m["decisions"].as_array() {
                                            if !decs.is_empty() {
                                                out.push_str(lang.t("\nDecisions:\n", "\nQuyết định:\n"));
                                                for d in decs {
                                                    out.push_str(&format!("- {}\n", d.as_str().unwrap_or("")));
                                                }
                                            }
                                        }
                                        copy_summary = Some(out);
                                    }
                                }
                                let raw_txt = m["transcript_text"].as_str().unwrap_or("");
                                if !raw_txt.is_empty() && secondary_button(ui, &pal, lang.t("Copy transcript", "Copy biên bản")).clicked() {
                                    copy_summary = Some(raw_txt.to_string());
                                }
                                if let Some(tf) = m["transcript_file"].as_str() {
                                    if !tf.is_empty() && secondary_button(ui, &pal, lang.t("Open file", "Mở biên bản")).clicked() {
                                        open_transcript = Some(self.store.base_dir.join(tf));
                                    }
                                }
                            });
                            ui.add_space(12.0);

                            // AI summary card
                            subtle_card(ui, pal.accent_soft, pal.accent_border, |ui| {
                                ui.label(RichText::new(lang.t("AI Summary", "Tóm tắt từ trợ lý AI")).size(12.5).strong().color(pal.accent));
                                ui.add_space(4.0);
                                if m["analysis_status"].as_str() == Some("analyzed") {
                                    ui.add(egui::Label::new(RichText::new(m["summary"].as_str().unwrap_or("")).size(14.0).color(pal.ink)).wrap());
                                    if let Some(decs) = m["decisions"].as_array() {
                                        if !decs.is_empty() {
                                            ui.add_space(8.0);
                                            ui.label(RichText::new(lang.t("Decisions", "Quyết định")).size(12.5).strong().color(pal.ink));
                                            for d in decs {
                                                ui.add(egui::Label::new(RichText::new(format!("• {}", d.as_str().unwrap_or(""))).size(13.5).color(pal.ink)).wrap());
                                            }
                                        }
                                    }
                                    if let Some(risks) = m["risks"].as_array() {
                                        if !risks.is_empty() {
                                            ui.add_space(8.0);
                                            ui.label(RichText::new(lang.t("Risks & Blockers", "Vướng mắc")).size(12.5).strong().color(pal.warn));
                                            for r in risks {
                                                ui.add(egui::Label::new(RichText::new(format!("• {}", r.as_str().unwrap_or(""))).color(pal.warn)).wrap());
                                            }
                                        }
                                    }
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(lang.t(
                                                "No AI summary yet. Click below and paste into your AI assistant chat.",
                                                "Chưa có tóm tắt AI. Bấm nút bên dưới rồi dán vào khung chat AI để tóm tắt ngay.",
                                            ))
                                            .color(pal.ink_secondary),
                                        )
                                        .wrap(),
                                    );
                                    ui.add_space(8.0);
                                    let mid_str = m["id"].as_str().unwrap_or("");
                                    let mtitle_str = m["title"].as_str().unwrap_or(mid_str);
                                    if clickable_pill(ui, lang.t("Copy AI summary prompt", "Copy lệnh nhờ AI tóm tắt"), pal.ink_on_accent, pal.accent).clicked() {
                                        copy_summary = Some(ai_summarize_prompt(mid_str, mtitle_str, lang));
                                    }
                                }
                            });

                            ui.add_space(16.0);
                            ui.label(RichText::new(lang.t("Raw Transcript", "Nguyên văn biên bản")).size(13.5).strong().color(pal.ink));
                            ui.add_space(6.0);

                            let txt = m["transcript_text"].as_str().unwrap_or("");
                            if txt.is_empty() {
                                ui.label(RichText::new(lang.t("No transcript content yet.", "Chưa có nội dung biên bản.")).color(pal.ink_muted));
                            } else {
                                let paras: Vec<&str> = txt.split("\n\n").filter(|s| !s.trim().is_empty()).collect();
                                let first_spk = paras
                                    .first()
                                    .and_then(|p| p.split(':').next())
                                    .unwrap_or("")
                                    .trim();
                                for para in paras {
                                    let trimmed = para.trim();
                                    subtle_card(ui, pal.bg_canvas, pal.border_subtle, |ui| {
                                        if let Some((spk, body)) = trimmed.split_once(':') {
                                            let spk = spk.trim();
                                            let (fg, bg) = if spk == first_spk {
                                                (pal.speaker_a_fg, pal.speaker_a_bg)
                                            } else {
                                                (pal.speaker_b_fg, pal.speaker_b_bg)
                                            };
                                            pill(ui, spk, fg, bg);
                                            ui.add_space(4.0);
                                            render_transcript_body(ui, &pal, body.trim());
                                        } else {
                                            render_transcript_body(ui, &pal, trimmed);
                                        }
                                    });
                                    ui.add_space(8.0);
                                }
                            }
                        });
                    } else {
                        surface_card(ui, &pal, |ui| {
                            ui.label(RichText::new(lang.t("Select a meeting on the left to read.", "Chọn một cuộc họp bên trái để đọc.")).color(pal.ink_muted));
                        });
                    }
                });
            });
        });

        if let Some(text) = copy_summary {
            ui.ctx().copy_text(text);
            self.notify(lang.t("Copied to clipboard", "Đã sao chép vào bộ nhớ tạm"));
        }
        if let Some(path) = open_transcript {
            Self::open_in_explorer(&path);
        }
        if let Some(person) = clicked_person {
            self.selected_person = Some(person);
        }
        if let Some(id) = clicked_id {
            self.selected_meeting_id = Some(id.clone());
            self.selected_meeting = self.store.get_meeting(&id);
        }
    }

    fn ui_actions(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let lang = self.lang;
        let mut toggle_add = false;
        Self::page_header(ui, &pal, lang.t("Action Items", "Việc cần làm"), |ui| {
            if primary_button(
                ui,
                &pal,
                if self.show_add_action {
                    lang.t("Close", "Đóng")
                } else {
                    lang.t("+ Add Action", "+ Thêm việc")
                },
            )
            .clicked()
            {
                toggle_add = true;
            }
        });
        if toggle_add {
            self.show_add_action = !self.show_add_action;
        }

        if self.show_add_action {
            surface_card(ui, &pal, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_action_title).desired_width(290.0).hint_text(lang.t("Action item title…", "Nội dung công việc…")));
                    ui.add(egui::TextEdit::singleline(&mut self.new_action_owner).desired_width(140.0).hint_text(lang.t("Owner", "Người phụ trách")));
                    ui.add(egui::TextEdit::singleline(&mut self.new_action_due).desired_width(110.0).hint_text("YYYY-MM-DD"));
                    if primary_button(ui, &pal, lang.t("Save", "Lưu")).clicked() && !self.new_action_title.trim().is_empty() {
                        let _ = self.store.upsert_action(&json!({
                            "title": self.new_action_title.trim(),
                            "owner": if self.new_action_owner.trim().is_empty() { lang.t("Unassigned", "Chưa phân công") } else { self.new_action_owner.trim() },
                            "due_date": self.new_action_due.trim(),
                            "status": "todo"
                        }));
                        self.new_action_title.clear();
                        self.new_action_owner.clear();
                        self.new_action_due.clear();
                        self.show_add_action = false;
                        self.actions = self.store.list_actions();
                        self.notify(lang.t("Action item added", "Đã thêm việc mới"));
                    }
                });
            });
            ui.add_space(12.0);
        }

        self.ui_pre_meeting_brief(ui);

        let arr = self.actions.as_array().cloned().unwrap_or_default();
        let total = arr.len();
        let mut counts = [0usize; 4]; // done, in_progress, blocked, todo
        let mut owners = Vec::new();
        for a in &arr {
            match a["status"].as_str().unwrap_or("todo") {
                "done" => counts[0] += 1,
                "in_progress" => counts[1] += 1,
                "blocked" => counts[2] += 1,
                _ => counts[3] += 1,
            }
            if let Some(o) = a["owner"].as_str() {
                if !o.is_empty() && !owners.contains(&o.to_string()) {
                    owners.push(o.to_string());
                }
            }
        }
        owners.sort();

        ui.columns(4, |cols| {
            metric_tile(&mut cols[0], &pal, lang.t("Total", "Tổng việc"), &total.to_string(), "", pal.ink);
            metric_tile(&mut cols[1], &pal, lang.t("Done", "Hoàn tất"), &counts[0].to_string(), "", pal.ok);
            metric_tile(&mut cols[2], &pal, lang.t("In Progress", "Đang làm"), &counts[1].to_string(), "", pal.accent);
            metric_tile(&mut cols[3], &pal, lang.t("Blocked", "Đang vướng"), &counts[2].to_string(), "", pal.danger);
        });
        ui.add_space(14.0);

        ui.horizontal_wrapped(|ui| {
            segmented_control(
                ui,
                &pal,
                &[
                    (ActionStatusFilter::All, lang.t("All", "Tất cả")),
                    (ActionStatusFilter::Todo, lang.t("To Do", "Chưa làm")),
                    (ActionStatusFilter::InProgress, lang.t("In Progress", "Đang làm")),
                    (ActionStatusFilter::Blocked, lang.t("Blocked", "Đang vướng")),
                    (ActionStatusFilter::Done, lang.t("Done", "Hoàn tất")),
                ],
                &mut self.action_filter,
            );
        });
        ui.add_space(12.0);

        let mut pending_change: Option<(String, String)> = None;
        let mut jump_meeting: Option<String> = None;
        let mut clicked_owner: Option<String> = None;
        let avail = ui.available_width();
        let actions_compact = avail < 700.0;
        let left_w = (avail * 0.64).max(320.0);
        let denom = total.max(1) as f32;

        let draw_actions_list = |ui: &mut egui::Ui,
                                 selected_person: &Option<String>,
                                 pending_change: &mut Option<(String, String)>,
                                 jump_meeting: &mut Option<String>,
                                 clicked_owner: &mut Option<String>| {
            surface_card(ui, &pal, |ui| {
                let mut shown = 0;
                let status_filter = self.action_filter.as_str();
                for a in &arr {
                    let st = a["status"].as_str().unwrap_or("todo");
                    let owner = a["owner"].as_str().unwrap_or("");
                    if let Some(person) = selected_person {
                        if owner != person.as_str() {
                            continue;
                        }
                    }
                    if !status_filter.is_empty() && st != status_filter {
                        continue;
                    }
                    if shown > 0 {
                        ui.separator();
                        ui.add_space(6.0);
                    }
                    shown += 1;
                    let id = a["id"].as_str().unwrap_or("");
                    let title = a["title"].as_str().unwrap_or("");
                    let due = a["due_date"].as_str().filter(|s| !s.is_empty()).unwrap_or("—");
                    let meeting_id = a["meeting_id"].as_str().unwrap_or("");
                    let is_done = st == "done";
                    let radar = action_radar(a);

                    let row_w = ui.available_width();
                    let text_w = (row_w - 172.0).max(150.0);
                    ui.horizontal(|ui| {
                        // Checkbox tròn 1 chạm kiểu Things 3
                        if round_checkbox(ui, &pal, is_done).clicked() {
                            let next = if is_done { "in_progress" } else { "done" };
                            *pending_change = Some((id.to_string(), next.to_string()));
                        }
                        ui.allocate_ui_with_layout(Vec2::new(text_w, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                            let mut t = RichText::new(title).size(14.0).color(if is_done { pal.ink_muted } else { pal.ink });
                            if is_done {
                                t = t.strikethrough();
                            } else {
                                t = t.strong();
                            }
                            ui.add(egui::Label::new(t).wrap());
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                if clickable_pill(ui, owner, pal.speaker_a_fg, pal.speaker_a_bg).clicked() {
                                    *clicked_owner = Some(owner.to_string());
                                }
                                ui.label(
                                    RichText::new(match lang {
                                        Lang::En => format!("Due {due}"),
                                        Lang::Vi => format!("Hạn {due}"),
                                    })
                                    .size(11.5)
                                    .color(pal.ink_muted),
                                );
                                match radar {
                                    Some(RadarAlert::Overdue(days)) => {
                                        pill(
                                            ui,
                                            &match lang {
                                                Lang::En => format!("Overdue {days}d"),
                                                Lang::Vi => format!("Quá hạn {days} ngày"),
                                            },
                                            pal.danger,
                                            pal.danger_soft,
                                        );
                                    }
                                    Some(RadarAlert::Stale) => {
                                        pill(ui, lang.t("Stale", "Treo nhiều tuần"), pal.warn, pal.warn_soft);
                                    }
                                    None => {}
                                }
                                if !meeting_id.is_empty() {
                                    if ui
                                        .link(RichText::new(lang.t("Transcript\u{00A0}→", "Biên\u{00A0}bản\u{00A0}→")).size(11.5).color(pal.accent))
                                        .clicked()
                                    {
                                        *jump_meeting = Some(meeting_id.to_string());
                                    }
                                }
                            });
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut curr = st.to_string();
                            egui::ComboBox::from_id_salt(format!("st_{id}"))
                                .selected_text(status_label(&curr, lang))
                                .width(114.0)
                                .show_ui(ui, |ui| {
                                    for opt in ["todo", "in_progress", "blocked", "done"] {
                                        if ui.selectable_value(&mut curr, opt.to_string(), status_label(opt, lang)).changed() {
                                            *pending_change = Some((id.to_string(), opt.to_string()));
                                        }
                                    }
                                });
                        });
                    });
                    ui.add_space(6.0);
                }
                if shown == 0 {
                    ui.label(RichText::new(lang.t("No action items match this filter.", "Không có việc nào khớp bộ lọc.")).color(pal.ink_muted));
                }
            });
        };

        let draw_stats = |ui: &mut egui::Ui| {
            surface_card(ui, &pal, |ui| {
                ui.label(RichText::new(lang.t("Progress", "Tiến độ")).size(15.0).strong().color(pal.ink));
                ui.add_space(10.0);
                for (lbl, n, col) in [
                    (lang.t("Done", "Hoàn tất"), counts[0], pal.ok),
                    (lang.t("In Progress", "Đang làm"), counts[1], pal.accent),
                    (lang.t("Blocked", "Đang vướng"), counts[2], pal.danger),
                    (lang.t("To Do", "Chưa làm"), counts[3], pal.ink_muted),
                ] {
                    let r = (n as f32) / denom;
                    bar_row(ui, &pal, lbl, &format!("{n}/{total}"), r, col);
                }
            });
            ui.add_space(12.0);
            surface_card(ui, &pal, |ui| {
                ui.label(RichText::new(lang.t("By Owner", "Theo người")).size(15.0).strong().color(pal.ink));
                ui.add_space(10.0);
                for o in &owners {
                    let cnt = arr.iter().filter(|a| a["owner"].as_str() == Some(o.as_str())).count();
                    let r = (cnt as f32) / denom;
                    bar_row(ui, &pal, o, &format!("{cnt}/{total}"), r, pal.accent);
                }
            });
        };

        if actions_compact {
            draw_actions_list(ui, &self.selected_person, &mut pending_change, &mut jump_meeting, &mut clicked_owner);
            ui.add_space(12.0);
            draw_stats(ui);
        } else {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(left_w, ui.available_height()), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    draw_actions_list(ui, &self.selected_person, &mut pending_change, &mut jump_meeting, &mut clicked_owner);
                });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    draw_stats(ui);
                });
            });
        }

        if let Some(o) = clicked_owner {
            self.selected_person = Some(o);
        }
        if let Some(mid) = jump_meeting {
            self.selected_meeting_id = Some(mid.clone());
            self.selected_meeting = self.store.get_meeting(&mid);
            self.tab = Tab::Meetings;
        }
        if let Some((aid, next_st)) = pending_change {
            match self.store.update_action_status(&aid, &next_st) {
                Ok(_) => {
                    let lbl = status_label(&next_st, lang);
                    self.notify(match lang {
                        Lang::En => format!("Moved to \"{lbl}\""),
                        Lang::Vi => format!("Đã chuyển sang \"{lbl}\""),
                    });
                    self.actions = self.store.list_actions();
                }
                Err(_) => self.notify(lang.t(
                    "Done items can only reopen to \"In Progress\"",
                    "Việc đã xong chỉ có thể mở lại sang \"Đang làm\"",
                )),
            }
        }
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let (hovering, dropped): (bool, Vec<std::path::PathBuf>) = ctx.input(|i| {
            let h = !i.raw.hovered_files.is_empty();
            let d = i
                .raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect();
            (h, d)
        });

        if !dropped.is_empty() {
            let mut imported = 0;
            let mut last_err = None;
            for path in dropped {
                match self.store.import_audio_file(&path) {
                    Ok(fname) => {
                        let _ = self.store.enqueue_job(&fname);
                        imported += 1;
                    }
                    Err(e) => last_err = Some(e),
                }
            }
            if imported > 0 {
                self.tab = Tab::Queue;
                self.refresh_all();
                self.notify(match lang {
                    Lang::En => format!("Imported {imported} file(s) and started transcribing"),
                    Lang::Vi => format!("Đã nhận {imported} file ghi âm và bắt đầu gỡ băng"),
                });
            } else if let Some(e) = last_err {
                self.notify(e);
            }
        }

        if hovering {
            let pal = self.pal;
            let rect = ctx.screen_rect().shrink(18.0);
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(
                rect,
                CornerRadius::same(18),
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 32),
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(18),
                Stroke::new(2.5_f32, pal.accent),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                lang.t(
                    "Drop audio files (.m4a, .mp3, .wav) to transcribe now",
                    "Thả file ghi âm (.m4a, .mp3, .wav) để gỡ băng ngay",
                ),
                egui::FontId::new(20.0, egui::FontFamily::Proportional),
                pal.accent,
            );
        }
    }

    fn ui_command_palette(&mut self, ctx: &egui::Context) {
        // Phím tắt Ctrl+K mở / Esc đóng
        let (toggle, close) = ctx.input(|i| {
            (
                (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(Key::K),
                i.key_pressed(Key::Escape),
            )
        });
        if toggle {
            self.palette_open = !self.palette_open;
            if self.palette_open {
                self.palette_query.clear();
                self.palette_focus_pending = true;
            }
        }
        if close && self.palette_open {
            self.palette_open = false;
        }
        if !self.palette_open {
            return;
        }

        let pal = self.pal;
        let lang = self.lang;
        let q = self.palette_query.trim().to_lowercase();
        let meetings = self.meetings.as_array().cloned().unwrap_or_default();
        let people = self.all_people();

        let mut close_now = false;
        let mut jump_tab: Option<Tab> = None;
        let mut jump_meeting: Option<String> = None;
        let mut pick_person: Option<String> = None;
        let mut do_toggle_dark = false;
        let mut do_toggle_lang = false;
        let mut open_add_action = false;

        egui::Window::new("spotlight_palette")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 96.0))
            .fixed_size(Vec2::new(500.0, 340.0))
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_surface)
                    .stroke(Stroke::new(1.0_f32, pal.border_strong))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.palette_query)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.t(
                            "Search meetings, people, or commands…",
                            "Tìm cuộc họp, người, hoặc lệnh nhanh…",
                        )),
                );
                if self.palette_focus_pending {
                    edit.request_focus();
                    self.palette_focus_pending = false;
                }
                ui.add_space(6.0);
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Quick commands
                    for (lbl, action_kind) in [
                        (lang.t("Go to Meetings", "Chuyển sang Cuộc họp"), 1),
                        (lang.t("Go to Action Items", "Chuyển sang Việc cần làm"), 2),
                        (lang.t("Go to Transcribe", "Chuyển sang Gỡ băng mới"), 3),
                        (lang.t("Go to Setup & AI", "Chuyển sang Cài đặt & AI"), 4),
                        (lang.t("+ Add new action item", "+ Thêm việc cần làm mới"), 5),
                        (lang.t("Toggle Light / Dark mode", "Đổi chế độ Sáng / Tối"), 6),
                        (lang.t("Switch language (English / Tiếng Việt)", "Đổi ngôn ngữ (English / Tiếng Việt)"), 7),
                    ] {
                        if !q.is_empty() && !lbl.to_lowercase().contains(&q) {
                            continue;
                        }
                        if ui.selectable_label(false, lbl).clicked() {
                            match action_kind {
                                1 => jump_tab = Some(Tab::Meetings),
                                2 => jump_tab = Some(Tab::Actions),
                                3 => jump_tab = Some(Tab::Queue),
                                4 => jump_tab = Some(Tab::Onboarding),
                                5 => {
                                    jump_tab = Some(Tab::Actions);
                                    open_add_action = true;
                                }
                                6 => do_toggle_dark = true,
                                _ => do_toggle_lang = true,
                            }
                            close_now = true;
                        }
                    }

                    // People
                    for p in &people {
                        let lbl = match lang {
                            Lang::En => format!("Pre-meeting brief · {p}"),
                            Lang::Vi => format!("Chuẩn bị họp với {p}"),
                        };
                        if !q.is_empty() && !lbl.to_lowercase().contains(&q) {
                            continue;
                        }
                        if ui.selectable_label(false, lbl).clicked() {
                            pick_person = Some(p.clone());
                            close_now = true;
                        }
                    }

                    // Meetings
                    for m in &meetings {
                        let title = m["title"].as_str().unwrap_or("");
                        let id = m["id"].as_str().unwrap_or("");
                        if !q.is_empty() && !title.to_lowercase().contains(&q) {
                            continue;
                        }
                        let lbl = match lang {
                            Lang::En => format!("Meeting: {title}"),
                            Lang::Vi => format!("Cuộc họp: {title}"),
                        };
                        if ui.selectable_label(false, lbl).clicked() {
                            jump_meeting = Some(id.to_string());
                            close_now = true;
                        }
                    }
                });
            });

        if let Some(t) = jump_tab {
            self.tab = t;
        }
        if open_add_action {
            self.show_add_action = true;
        }
        if let Some(mid) = jump_meeting {
            self.selected_meeting_id = Some(mid.clone());
            self.selected_meeting = self.store.get_meeting(&mid);
            self.tab = Tab::Meetings;
        }
        if let Some(p) = pick_person {
            self.selected_person = Some(p);
            self.tab = Tab::Actions;
        }
        if do_toggle_dark {
            self.toggle_dark_mode(ctx);
        }
        if do_toggle_lang {
            self.toggle_lang(ctx);
        }
        if close_now {
            self.palette_open = false;
        }
    }
}

impl eframe::App for HubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dl_done_model = {
            let mut st = self.model_dl.lock().unwrap();
            match &*st {
                ModelDownloadState::Downloading { .. } => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                    None
                }
                ModelDownloadState::Done { model_id } => {
                    let mid = model_id.clone();
                    *st = ModelDownloadState::Idle;
                    Some(mid)
                }
                _ => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(1200));
                    None
                }
            }
        };
        if let Some(mid) = dl_done_model {
            self.selected_model = mid;
            self.cfg = self.store.get_config();
            let lang = self.lang;
            self.notify(lang.t(
                "Model downloaded — ready for offline transcription",
                "Đã tải xong model — sẵn sàng gỡ băng offline",
            ));
        }
        if matches!(*self.update_state.lock().unwrap(), UpdateState::ReadyToRestart) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.cfg = self.store.get_config();
        self.jobs = self.store.list_jobs();
        let mut newly_done_name: Option<String> = None;
        if let Some(arr) = self.jobs.as_array() {
            for j in arr {
                if j["status"].as_str() == Some("done") {
                    if let Some(id) = j["id"].as_str() {
                        if self.known_done_jobs.insert(id.to_string()) {
                            newly_done_name = Some(j["file_name"].as_str().unwrap_or("").to_string());
                        }
                    }
                }
            }
        }
        if let Some(fname) = newly_done_name {
            self.audio = self.store.list_audio();
            self.meetings = self.store.list_meetings();
            let lang = self.lang;
            self.notify(match lang {
                Lang::En => format!("Finished transcribing {fname} — click 'Read Transcript' now!"),
                Lang::Vi => format!("Gỡ băng xong {fname} — bấm 'Xem biên bản' để đọc ngay!"),
            });
        }

        self.ui_sidebar(ctx);

        if let Some((msg, at)) = &self.toast {
            if at.elapsed().as_secs_f32() < 3.5 {
                let msg = msg.clone();
                let pal = self.pal;
                egui::TopBottomPanel::bottom("toast_bar")
                    .frame(
                        egui::Frame::new()
                            .fill(pal.ink)
                            .inner_margin(Margin::symmetric(18, 9)),
                    )
                    .show(ctx, |ui| {
                        ui.label(RichText::new(msg).size(13.0).color(pal.bg_canvas));
                    });
            }
        }

        let pal = self.pal;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_canvas)
                    .inner_margin(Margin::symmetric(28, 22)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Onboarding => self.ui_onboarding(ui),
                    Tab::Queue => self.ui_queue(ui),
                    Tab::Meetings => self.ui_meetings(ui),
                    Tab::Actions => self.ui_actions(ui),
                });
            });

        self.handle_drag_and_drop(ctx);
        self.ui_command_palette(ctx);
    }
}

fn render_transcript_body(ui: &mut egui::Ui, pal: &Palette, body: &str) {
    const MARKER: &str = "[không nghe rõ]";
    if !body.contains(MARKER) {
        ui.add(egui::Label::new(RichText::new(body).size(14.5).color(pal.ink)).wrap());
        return;
    }
    let mut job = egui::text::LayoutJob::default();
    let normal = egui::TextFormat {
        font_id: egui::FontId::new(14.5, egui::FontFamily::Proportional),
        color: pal.ink,
        ..Default::default()
    };
    let unclear = egui::TextFormat {
        font_id: egui::FontId::new(13.5, egui::FontFamily::Proportional),
        color: pal.warn,
        background: pal.warn_soft,
        ..Default::default()
    };
    let mut rest = body;
    while let Some(idx) = rest.find(MARKER) {
        if idx > 0 {
            job.append(&rest[..idx], 0.0, normal.clone());
        }
        job.append(MARKER, 0.0, unclear.clone());
        rest = &rest[idx + MARKER.len()..];
    }
    if !rest.is_empty() {
        job.append(rest, 0.0, normal);
    }
    ui.add(egui::Label::new(job).wrap());
}

#[cfg(any(target_os = "windows", test))]
fn normalize_windows_path_str(raw: &str) -> String {
    let stripped = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    };
    stripped.replace('/', r"\")
}

fn prepare_explorer_path(path: &std::path::Path) -> std::path::PathBuf {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(target_os = "windows")]
    {
        std::path::PathBuf::from(normalize_windows_path_str(&resolved.to_string_lossy()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        resolved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_windows_explorer_paths() {
        assert_eq!(
            normalize_windows_path_str(r"D:\App\Output/2026-12-30_demo.txt"),
            r"D:\App\Output\2026-12-30_demo.txt"
        );
        assert_eq!(
            normalize_windows_path_str(r"\\?\D:\App\Output/demo.txt"),
            r"D:\App\Output\demo.txt"
        );
        assert_eq!(
            normalize_windows_path_str(r"\\?\UNC\server\share/file.txt"),
            r"\\server\share\file.txt"
        );
    }
}
