use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use anyhow::bail;
use godeye::{
    config::{redact, Config},
    engine, normalize, report,
    sources::SourceSpec,
};
use reqwest::{multipart::Part, Client};
use serde_json::{json, Value};
use tokio::time::sleep;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

const HELP: &str = "GodEye — OSINT по открытым источникам.\n\
/scan <номер, @ник, email, имя> — запустить поиск\n\
/scan — затем отправить сиды следующим сообщением\n\
Можно приложить фото: оно будет использовано как эталон\n\
/report — повторить последний отчёт\n\
/level 1|2|3 — уровень поиска (1 — только надёжное, 3 — всё, включая неточное)\n\
/menu — меню всех функций\n\
/purge — очистить состояние\n\
/help — эта справка\n\
Данные не сохраняются. Используйте только законно.";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let cfg = Config::from_env();
    init_logging();
    cfg.validate()?;
    let sources = engine::load_sources(&cfg)?;
    info!("источников загружено: {}", sources.len());

    if std::env::args().any(|arg| arg == "--check") {
        info!("проверка конфигурации пройдена");
        return Ok(());
    }
    if cfg.bot_token.is_empty() {
        bail!("BOT_TOKEN не задан; скопируйте .env.example в .env");
    }

    let shutdown = Arc::new(AtomicBool::new(false));
    {
        let flag = shutdown.clone();
        tokio::spawn(async move {
            let _ = tokio::signal::ctrl_c().await;
            flag.store(true, Ordering::SeqCst);
        });
    }
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let flag = shutdown.clone();
        tokio::spawn(async move {
            if let Ok(mut terminate) = signal(SignalKind::terminate()) {
                terminate.recv().await;
                flag.store(true, Ordering::SeqCst);
            }
        });
    }

    let client = Client::builder()
        .pool_max_idle_per_host(32)
        .http2_adaptive_window(true)
        .build()?;
    set_commands(&client, &cfg).await;

    let args: Vec<String> = std::env::args().collect();
    if let Some(position) = args.iter().position(|arg| arg == "--scan") {
        let level = args
            .iter()
            .position(|arg| arg == "--level")
            .and_then(|index| args.get(index + 1))
            .and_then(|value| value.parse::<u8>().ok())
            .unwrap_or(cfg.search_level);
        let text = args
            .get(position + 1)
            .filter(|value| !value.starts_with("--"))
            .cloned()
            .unwrap_or_default();
        let seeds = normalize::parse_seeds(&text, None);
        if seeds.is_empty() {
            bail!("не распознаны идентификаторы");
        }
        let result = engine::scan(&cfg, client.clone(), sources, seeds, None, level).await;
        println!("{}", report::markdown(&result));
        return Ok(());
    }

    let mut offset = 0i64;
    let mut state = BotState::default();
    info!("GodEye запущен");

    while !shutdown.load(Ordering::SeqCst) {
        let url = format!(
            "https://api.telegram.org/bot{}/getUpdates?offset={}&timeout=10",
            cfg.bot_token, offset
        );
        let response = client
            .get(&url)
            .timeout(Duration::from_secs(15))
            .send()
            .await;
        let body = match response {
            Ok(response) => response.text().await.unwrap_or_default(),
            Err(error) => {
                log_error(&cfg, "getUpdates", &error);
                sleep(Duration::from_secs(2)).await;
                continue;
            }
        };
        let value: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        if value["ok"].as_bool() != Some(true) {
            warn!("Telegram вернул некорректный ответ");
            sleep(Duration::from_secs(2)).await;
            continue;
        }
        let empty = Vec::new();
        let updates = value["result"].as_array().unwrap_or(&empty);
        for update in updates {
            if let Some(id) = update["update_id"].as_i64() {
                offset = offset.max(id + 1);
            }
            let callback = &update["callback_query"];
            if !callback.is_null() {
                handle_callback(&client, &cfg, &sources, callback, &mut state).await;
                continue;
            }
            let message = &update["message"];
            if message.is_null() {
                continue;
            }
            let chat_id = message["chat"]["id"].as_i64().unwrap_or(0);
            if chat_id == 0 {
                continue;
            }
            if !cfg.is_allowed(chat_id) {
                warn!("отказ в доступе: chat_id={}", chat_id);
                send_message(&client, &cfg, chat_id, "Доступ запрещён").await;
                continue;
            }
            let text = message["text"]
                .as_str()
                .or_else(|| message["caption"].as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let file_id = message["photo"]
                .as_array()
                .and_then(|items| items.last())
                .and_then(|item| item["file_id"].as_str())
                .map(str::to_string);
            let photo = match file_id {
                Some(id) => download_photo(&client, &cfg, &id).await,
                None => None,
            };

            if text.starts_with("/start") || text.starts_with("/menu") {
                send_menu(&client, &cfg, chat_id, "GodEye — выберите функцию:").await;
                continue;
            }
            if text.starts_with("/help") {
                send_message(&client, &cfg, chat_id, HELP).await;
                continue;
            }
            if text.starts_with("/purge") {
                state.awaiting.remove(&chat_id);
                state.last_report.remove(&chat_id);
                state.last_seeds.remove(&chat_id);
                send_message(&client, &cfg, chat_id, "Состояние очищено").await;
                info!("purge: chat_id={}", chat_id);
                continue;
            }
            if let Some(value) = text.strip_prefix("/level") {
                let level = value.trim().parse::<u8>().unwrap_or(0);
                if (1..=3).contains(&level) {
                    state.levels.insert(chat_id, level);
                    send_message(
                        &client,
                        &cfg,
                        chat_id,
                        &format!("Уровень поиска: {}", level),
                    )
                    .await;
                } else {
                    send_message(&client, &cfg, chat_id, "Уровень: 1, 2 или 3").await;
                }
                continue;
            }
            if text.starts_with("/report") {
                if let Some(cached) = state.last_report.get(&chat_id) {
                    for chunk in chunks(cached, 3500) {
                        send_message(&client, &cfg, chat_id, &chunk).await;
                    }
                } else {
                    send_message(&client, &cfg, chat_id, "Отчёта пока нет").await;
                }
                continue;
            }
            if let Some(args) = text.strip_prefix("/scan") {
                let args = args.trim();
                if args.is_empty() {
                    state.awaiting.insert(chat_id, photo);
                    send_message(
                        &client,
                        &cfg,
                        chat_id,
                        "Жду сиды: номер, @ник, email или имя",
                    )
                    .await;
                } else {
                    run_scan(
                        &client,
                        &cfg,
                        &sources,
                        args,
                        photo,
                        &mut ScanSession {
                            chat_id,
                            level: state
                                .levels
                                .get(&chat_id)
                                .copied()
                                .unwrap_or(cfg.search_level),
                            last_report: &mut state.last_report,
                            last_seeds: &mut state.last_seeds,
                            ask_accuracy: true,
                        },
                    )
                    .await;
                }
                continue;
            }
            if let Some(stored_photo) = state.awaiting.remove(&chat_id) {
                let chosen = photo.or(stored_photo);
                run_scan(
                    &client,
                    &cfg,
                    &sources,
                    &text,
                    chosen,
                    &mut ScanSession {
                        chat_id,
                        level: state
                            .levels
                            .get(&chat_id)
                            .copied()
                            .unwrap_or(cfg.search_level),
                        last_report: &mut state.last_report,
                        last_seeds: &mut state.last_seeds,
                        ask_accuracy: true,
                    },
                )
                .await;
                continue;
            }
            if photo.is_some() {
                state.awaiting.insert(chat_id, photo);
                send_message(
                    &client,
                    &cfg,
                    chat_id,
                    "Фото получено. Отправьте сиды текстом.",
                )
                .await;
            }
        }
    }
    info!("GodEye остановлен");
    Ok(())
}

fn init_logging() {
    let level = std::env::var("LOG_LEVEL").unwrap_or_else(|_| "info".to_string());
    let filter =
        EnvFilter::try_new(format!("godeye={}", level)).unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn set_commands(client: &Client, cfg: &Config) {
    let commands = json!([
        {"command": "start", "description": "Запуск и меню"},
        {"command": "menu", "description": "Меню всех функций"},
        {"command": "scan", "description": "Поиск по номеру, нику, email или имени"},
        {"command": "level", "description": "Уровень поиска: 1, 2 или 3"},
        {"command": "report", "description": "Повторить последний отчёт"},
        {"command": "purge", "description": "Очистить состояние"},
        {"command": "help", "description": "Справка"}
    ]);
    let body = json!({
        "commands": commands,
        "scope": {"type": "default"},
        "language_code": ""
    });
    let url = format!(
        "https://api.telegram.org/bot{}/setMyCommands",
        cfg.bot_token
    );
    if let Err(error) = client.post(&url).json(&body).send().await {
        log_error(cfg, "setMyCommands", &error);
    }
}

fn menu_keyboard() -> Value {
    json!({
        "inline_keyboard": [
            [
                {"text": "Сканировать", "callback_data": "menu_scan"},
                {"text": "Уровень поиска", "callback_data": "menu_level"}
            ],
            [
                {"text": "Отчёт", "callback_data": "menu_report"},
                {"text": "Очистить", "callback_data": "menu_purge"}
            ],
            [
                {"text": "Справка", "callback_data": "menu_help"}
            ]
        ]
    })
}

fn accuracy_keyboard(level: u8) -> Value {
    let mark = |value: u8| {
        if value == level {
            format!("[{}]", value)
        } else {
            value.to_string()
        }
    };
    json!({
        "inline_keyboard": [[
            {"text": mark(1), "callback_data": "acc_1"},
            {"text": mark(2), "callback_data": "acc_2"},
            {"text": mark(3), "callback_data": "acc_3"}
        ]]
    })
}

async fn send_accuracy_prompt(client: &Client, cfg: &Config, chat_id: i64, level: u8) {
    let url = format!("https://api.telegram.org/bot{}/sendMessage", cfg.bot_token);
    let body = json!({
        "chat_id": chat_id,
        "text": format!("Точность поиска? Сейчас: уровень {}", level),
        "reply_markup": accuracy_keyboard(level)
    });
    if let Err(error) = client.post(&url).json(&body).send().await {
        log_error(cfg, "sendAccuracyPrompt", &error);
    }
}

async fn send_menu(client: &Client, cfg: &Config, chat_id: i64, text: &str) {
    let url = format!("https://api.telegram.org/bot{}/sendMessage", cfg.bot_token);
    let body = json!({
        "chat_id": chat_id,
        "text": text,
        "reply_markup": menu_keyboard()
    });
    if let Err(error) = client.post(&url).json(&body).send().await {
        log_error(cfg, "sendMenu", &error);
    }
}

async fn answer_callback(client: &Client, cfg: &Config, callback_id: &str) {
    let url = format!(
        "https://api.telegram.org/bot{}/answerCallbackQuery?callback_query_id={}",
        cfg.bot_token,
        urlencoding::encode(callback_id)
    );
    if let Err(error) = client.get(&url).send().await {
        log_error(cfg, "answerCallbackQuery", &error);
    }
}

async fn handle_callback(
    client: &Client,
    cfg: &Config,
    sources: &[SourceSpec],
    callback: &Value,
    state: &mut BotState,
) {
    let callback_id = callback["id"].as_str().unwrap_or("").to_string();
    if callback_id.is_empty() {
        return;
    }
    let chat_id = callback["message"]["chat"]["id"].as_i64().unwrap_or(0);
    let data = callback["data"].as_str().unwrap_or("");
    if chat_id != 0 && !cfg.is_allowed(chat_id) {
        send_message(client, cfg, chat_id, "Доступ запрещён").await;
        answer_callback(client, cfg, &callback_id).await;
        return;
    }
    match data {
        "menu_scan" => {
            state.awaiting.insert(chat_id, None);
            send_message(client, cfg, chat_id, "Жду сиды: номер, @ник, email или имя").await;
        }
        "menu_level" => {
            let level = state
                .levels
                .get(&chat_id)
                .copied()
                .unwrap_or(cfg.search_level);
            send_message(
                client,
                cfg,
                chat_id,
                &format!("Уровень поиска: {}. Измените командой /level 1|2|3", level),
            )
            .await;
        }
        "menu_report" => {
            if let Some(cached) = state.last_report.get(&chat_id) {
                for chunk in chunks(cached, 3500) {
                    send_message(client, cfg, chat_id, &chunk).await;
                }
            } else {
                send_message(client, cfg, chat_id, "Отчёта пока нет").await;
            }
        }
        "menu_purge" => {
            state.awaiting.remove(&chat_id);
            state.last_report.remove(&chat_id);
            state.last_seeds.remove(&chat_id);
            send_message(client, cfg, chat_id, "Состояние очищено").await;
        }
        "menu_help" => {
            send_message(client, cfg, chat_id, HELP).await;
        }
        _ => {
            if let Some(level) = data.strip_prefix("acc_").and_then(|v| v.parse::<u8>().ok()) {
                if (1..=3).contains(&level) {
                    state.levels.insert(chat_id, level);
                    send_message(
                        client,
                        cfg,
                        chat_id,
                        &format!("Точность: уровень {}", level),
                    )
                    .await;
                    if let Some((text, photo)) = state.last_seeds.get(&chat_id).cloned() {
                        run_scan(
                            client,
                            cfg,
                            sources,
                            &text,
                            photo,
                            &mut ScanSession {
                                chat_id,
                                level,
                                last_report: &mut state.last_report,
                                last_seeds: &mut state.last_seeds,
                                ask_accuracy: false,
                            },
                        )
                        .await;
                    }
                }
            }
        }
    }
    answer_callback(client, cfg, &callback_id).await;
}

fn log_error(cfg: &Config, context: &str, error: &dyn std::fmt::Display) {
    error!(
        "{}: {}",
        context,
        redact(&error.to_string(), &cfg.bot_token)
    );
}

#[derive(Default)]
struct BotState {
    awaiting: HashMap<i64, Option<Vec<u8>>>,
    last_report: HashMap<i64, String>,
    levels: HashMap<i64, u8>,
    last_seeds: HashMap<i64, (String, Option<Vec<u8>>)>,
}

struct ScanSession<'a> {
    chat_id: i64,
    level: u8,
    ask_accuracy: bool,
    last_report: &'a mut HashMap<i64, String>,
    last_seeds: &'a mut HashMap<i64, (String, Option<Vec<u8>>)>,
}

async fn run_scan(
    client: &Client,
    cfg: &Config,
    sources: &[SourceSpec],
    text: &str,
    photo: Option<Vec<u8>>,
    session: &mut ScanSession<'_>,
) {
    let chat_id = session.chat_id;
    let level = session.level;
    session
        .last_seeds
        .insert(chat_id, (text.to_string(), photo.clone()));
    let seeds = normalize::parse_seeds(text, photo.as_deref());
    if seeds.is_empty() {
        send_message(client, cfg, chat_id, "Не распознал идентификаторы. Пример: /scan +79001234567 @user mail@example.com Иван Иванов").await;
        return;
    }
    info!("scan: chat_id={}, identifiers={}", chat_id, seeds.len());
    send_message(
        client,
        cfg,
        chat_id,
        &format!("Сканирую {} идентификаторов...", seeds.len()),
    )
    .await;
    let result = engine::scan(cfg, client.clone(), sources.to_vec(), seeds, photo, level).await;
    info!(
        "scan done: level={}, findings={}, candidates={}, coverage={}",
        level,
        result.findings.len(),
        result.candidates.len(),
        result.coverage()
    );
    let html = report::telegram_html(&result);
    if level == 1 {
        send_message(client, cfg, chat_id, &html).await;
    } else {
        for chunk in chunks(&html, 3500) {
            send_message(client, cfg, chat_id, &chunk).await;
        }
    }
    session.last_report.insert(chat_id, html);
    if session.ask_accuracy {
        send_accuracy_prompt(client, cfg, chat_id, level).await;
    }
    let json = result.to_json();
    send_document(
        client,
        cfg,
        chat_id,
        json.as_bytes(),
        "godeye_report.json",
        "JSON report",
    )
    .await;
    if let Ok(png) = report::graph_png(&result, &result.candidates) {
        send_photo(client, cfg, chat_id, &png).await;
    } else {
        warn!("не удалось отрендерить граф");
    }
}

fn chunks(text: &str, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if current.len() + line.len() + 1 > limit {
            out.push(current.clone());
            current.clear();
        }
        current.push_str(line);
        current.push('\n');
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

async fn download_photo(client: &Client, cfg: &Config, file_id: &str) -> Option<Vec<u8>> {
    let url = format!(
        "https://api.telegram.org/bot{}/getFile?file_id={}",
        cfg.bot_token, file_id
    );
    let info: Value = client.get(&url).send().await.ok()?.json().await.ok()?;
    let path = info["result"]["file_path"].as_str()?;
    let file_url = format!(
        "https://api.telegram.org/file/bot{}/{}",
        cfg.bot_token, path
    );
    client
        .get(&file_url)
        .send()
        .await
        .ok()?
        .bytes()
        .await
        .ok()
        .map(|bytes| bytes.to_vec())
}

async fn send_message(client: &Client, cfg: &Config, chat_id: i64, text: &str) {
    let url = format!(
        "https://api.telegram.org/bot{}/sendMessage?chat_id={}&parse_mode=HTML&text={}",
        cfg.bot_token,
        chat_id,
        urlencoding::encode(text)
    );
    if let Err(error) = client.get(&url).send().await {
        log_error(cfg, "sendMessage", &error);
    }
}

async fn send_document(
    client: &Client,
    cfg: &Config,
    chat_id: i64,
    bytes: &[u8],
    name: &str,
    caption: &str,
) {
    let url = format!("https://api.telegram.org/bot{}/sendDocument", cfg.bot_token);
    let form = reqwest::multipart::Form::new()
        .text("chat_id", chat_id.to_string())
        .text("caption", caption.to_string())
        .part(
            "document",
            Part::bytes(bytes.to_vec()).file_name(name.to_string()),
        );
    if let Err(error) = client.post(&url).multipart(form).send().await {
        log_error(cfg, "sendDocument", &error);
    }
}

async fn send_photo(client: &Client, cfg: &Config, chat_id: i64, bytes: &[u8]) {
    let url = format!("https://api.telegram.org/bot{}/sendPhoto", cfg.bot_token);
    let form = reqwest::multipart::Form::new()
        .text("chat_id", chat_id.to_string())
        .text("caption", "GodEye link graph")
        .part(
            "photo",
            Part::bytes(bytes.to_vec()).file_name("graph.png".to_string()),
        );
    if let Err(error) = client.post(&url).multipart(form).send().await {
        log_error(cfg, "sendPhoto", &error);
    }
}
