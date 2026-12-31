#![forbid(unsafe_code)]

mod action_fsm;
mod asr_tiny;
mod gui;
mod i18n;
mod icon;
mod mcp;
mod mcp_installer;
mod path_guard;
mod storage;
mod theme;
mod updater;

use crate::gui::{HubApp, Tab};
use crate::mcp::handle_mcp;
use crate::storage::HubStore;
use serde_json::{json, Value};
use std::env;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

const MCP_SESSION_ID: &str = "transcrible-hub-local";

fn add_cors_headers<R: io::Read>(mut resp: Response<R>) -> Response<R> {
    for (k, v) in [
        ("Access-Control-Allow-Origin", "*"),
        ("Access-Control-Allow-Headers", "Content-Type, Accept, Mcp-Session-Id"),
        ("Access-Control-Allow-Methods", "GET, POST, DELETE, OPTIONS"),
        ("Mcp-Session-Id", MCP_SESSION_ID),
    ] {
        if let Ok(h) = Header::from_bytes(k, v) {
            resp = resp.with_header(h);
        }
    }
    resp
}

fn respond_json(req: Request, status: u16, val: &Value) {
    let body = val.to_string();
    let header = Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap();
    let resp = add_cors_headers(
        Response::from_string(body)
            .with_status_code(StatusCode(status))
            .with_header(header),
    );
    let _ = req.respond(resp);
}

fn respond_empty(req: Request, status: u16) {
    let resp = add_cors_headers(Response::empty(StatusCode(status)));
    let _ = req.respond(resp);
}

fn read_json_body(req: &mut Request) -> Value {
    let mut s = String::new();
    let _ = req.as_reader().read_to_string(&mut s);
    serde_json::from_str(&s).unwrap_or_else(|_| json!({}))
}

fn run_stdio(store: Arc<HubStore>) {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines().flatten() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = serde_json::from_str(trimmed).unwrap_or_else(|_| json!({}));
        if let Some(resp) = handle_mcp(&store, &req) {
            let _ = writeln!(stdout, "{}", resp);
            let _ = stdout.flush();
        }
    }
}

fn run_mcp_http_server(store: Arc<HubStore>, port: u16) {
    let addr = format!("127.0.0.1:{port}");
    let Ok(server) = Server::http(&addr) else {
        eprintln!("[transcrible-hub] Không mở được cổng MCP {addr}");
        return;
    };
    for mut req in server.incoming_requests() {
        let method = req.method().clone();
        let url_path = req.url().split('?').next().unwrap_or("/").to_string();
        match (method, url_path.as_str()) {
            (Method::Get, "/api/health") => {
                respond_json(
                    req,
                    200,
                    &json!({"ok": true, "engine": "rust_native_desktop", "mcp_port": port}),
                );
            }
            (Method::Options, "/mcp") => respond_empty(req, 204),
            (Method::Delete, "/mcp") => respond_empty(req, 200),
            (Method::Get, "/mcp") => respond_empty(req, 405),
            (Method::Post, "/mcp") => {
                let body = read_json_body(&mut req);
                match handle_mcp(&store, &body) {
                    Some(resp) => respond_json(req, 200, &resp),
                    None => respond_empty(req, 202),
                }
            }
            _ => respond_json(req, 404, &json!({"error": "Only /mcp and /api/health are exposed"})),
        }
    }
}

fn main() {
    let mut port: u16 = 8765;
    let mut stdio_mode = false;
    let mut headless_mode = false;
    let mut fixtures_mode = false;
    let mut force_dark: Option<bool> = None;
    let mut force_lang: Option<i18n::Lang> = None;
    let mut explicit_tab: Option<u8> = None;
    let mut win_size: [f32; 2] = [1160.0, 740.0];
    let mut data_dir_arg: Option<PathBuf> = None;
    let mut bench_audio: Option<PathBuf> = None;
    let mut bench_out_dir: Option<PathBuf> = None;

    let args: Vec<String> = env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if i + 1 < args.len() => {
                port = args[i + 1].parse().unwrap_or(8765);
                i += 2;
            }
            "--data-dir" if i + 1 < args.len() => {
                data_dir_arg = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--tab" if i + 1 < args.len() => {
                explicit_tab = args[i + 1].parse().ok();
                i += 2;
            }
            "--size" if i + 1 < args.len() => {
                if let Some((w, h)) = args[i + 1].split_once('x') {
                    if let (Ok(wf), Ok(hf)) = (w.parse::<f32>(), h.parse::<f32>()) {
                        win_size = [wf, hf];
                    }
                }
                i += 2;
            }
            "--dark" => {
                force_dark = Some(true);
                i += 1;
            }
            "--lang" if i + 1 < args.len() => {
                force_lang = Some(i18n::Lang::from_code(Some(&args[i + 1])));
                i += 2;
            }
            "--fixtures" => {
                fixtures_mode = true;
                i += 1;
            }
            "--stdio" => {
                stdio_mode = true;
                i += 1;
            }
            "--headless" => {
                headless_mode = true;
                i += 1;
            }
            "--bench-tinyasr" if i + 1 < args.len() => {
                bench_audio = Some(PathBuf::from(&args[i + 1]));
                if i + 2 < args.len() && !args[i + 2].starts_with("--") {
                    bench_out_dir = Some(PathBuf::from(&args[i + 2]));
                    i += 3;
                } else {
                    i += 2;
                }
            }
            _ => i += 1,
        }
    }

    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| env::current_dir().unwrap());
    let in_cargo_target = exe_dir
        .file_name()
        .is_some_and(|n| n == "release" || n == "debug")
        && exe_dir
            .parent()
            .and_then(|p| p.file_name())
            .is_some_and(|n| n == "target");
    let (hub_dir, default_base_dir) = if exe_dir.join("bridge").is_dir() {
        let base = exe_dir
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| exe_dir.clone());
        (exe_dir.clone(), base)
    } else if in_cargo_target {
        let hub = exe_dir
            .parent()
            .and_then(|p| p.parent())
            .map(PathBuf::from)
            .unwrap_or_else(|| exe_dir.clone());
        let base = hub
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| hub.clone());
        (hub, base)
    } else {
        // Portable standalone release (e.g. MiTx.exe inside unzipped folder)
        (exe_dir.clone(), exe_dir.clone())
    };
    let base_dir = if let Some(d) = data_dir_arg {
        d
    } else if fixtures_mode {
        hub_dir.join("tests").join("fixtures")
    } else {
        default_base_dir
    };

    let store = Arc::new(HubStore::new(base_dir, hub_dir));
    if let Some(audio_path) = bench_audio {
        let out_dir = bench_out_dir.unwrap_or_else(|| store.output_dir.clone());
        let models_dir = store.data_dir.join("models").join("tinyasr");
        let threads = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2)
            .clamp(1, 8);
        let t0 = std::time::Instant::now();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        match asr_tiny::transcribe_file(&audio_path, &out_dir, &models_dir, threads, &cancel, |pct, msg| {
            println!("[{pct:3}%] {msg}");
        }) {
            Ok(out_path) => {
                let elapsed = t0.elapsed().as_secs_f32();
                let chars = std::fs::read_to_string(&out_path)
                    .map(|s| s.chars().count())
                    .unwrap_or(0);
                println!("OK elapsed={elapsed:.2}s threads={threads} chars={chars} out={}", out_path.display());
            }
            Err(e) => {
                eprintln!("ERR: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if stdio_mode {
        run_stdio(store);
        return;
    }
    if headless_mode {
        run_mcp_http_server(store, port);
        return;
    }

    // Chạy cổng MCP Streamable HTTP (127.0.0.1:8765/mcp) ngầm trong chính .exe
    let mcp_store = Arc::clone(&store);
    thread::spawn(move || run_mcp_http_server(mcp_store, port));

    // Mở cửa sổ Desktop Native Rust (eframe / egui) với icon thương hiệu riêng
    let startup_lang =
        force_lang.unwrap_or_else(|| i18n::Lang::from_code(store.get_config()["language"].as_str()));
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size(win_size)
            .with_min_inner_size([860.0, 560.0])
            .with_title(startup_lang.window_title())
            .with_icon(icon::app_icon()),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Transcrible Hub",
        options,
        Box::new(move |cc| {
            Ok(Box::new(HubApp::new(
                cc,
                store,
                port,
                explicit_tab.map(Tab::from_index),
                force_dark,
                force_lang,
            )))
        }),
    );
}
