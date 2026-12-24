//! AI Studio: статья по ссылке (без LLM) + генерация картинок Pollinations.

use axum::extract::State;
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{auth::AuthUser, state::AppState};

#[derive(Deserialize)]
pub struct ArticleReq {
    pub url: String,
}

/// POST /aistudio/article — статья по ссылке → markdown-пост.
/// Как в v0.1: собственный парсер HTML, ~5 сек, без LLM.
pub async fn article(
    _auth: AuthUser, State(state): State<AppState>, Json(req): Json<ArticleReq>,
) -> impl IntoResponse {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) CipherChat/0.2")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .unwrap();
    let html = match client.get(&req.url).send().await {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(e) => {
            return (axum::http::StatusCode::BAD_GATEWAY,
                Json(json!({"error": format!("не удалось загрузить страницу: {e}")}))).into_response()
        }
    };
    if html.is_empty() {
        return (axum::http::StatusCode::BAD_GATEWAY,
            Json(json!({"error": "пустая страница"}))).into_response();
    }

    let title = extract_tag(&html, "<title>", "</title>")
        .or_else(|| extract_meta(&html, "property", "og:title"))
        .unwrap_or_else(|| "Без заголовка".into());
    let description = extract_meta(&html, "name", "description")
        .or_else(|| extract_meta(&html, "property", "og:description"))
        .unwrap_or_default();

    // Основной текст: <p>…</p>
    let paragraphs = extract_paragraphs(&html);
    // og:image → качаем к себе
    let mut images_md = String::new();
    if let Some(img) = extract_meta(&html, "property", "og:image") {
        if let Some(local) = download_image(&state, &img).await {
            images_md = format!("![{}]({})\n\n", title.replace(']', ""), local);
        }
    }

    let host = reqwest::Url::parse(&req.url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();

    let mut text = String::new();
    for p in paragraphs.iter().take(12) {
        let p = p.trim();
        if p.len() > 60 {
            text.push_str(p);
            text.push_str("\n\n");
        }
    }
    if text.is_empty() && !description.is_empty() {
        text = format!("{description}\n\n");
    }

    let markdown = format!(
        "## {title}\n\n{images_md}{text}\n> Источник: [{host}]({url})",
        url = req.url
    );
    (axum::http::StatusCode::OK, Json(json!({ "title": title, "markdown": markdown }))).into_response()
}

#[derive(Deserialize)]
pub struct ImageReq {
    pub prompt: String,
    #[serde(default = "default_size")] pub size: String,
}
fn default_size() -> String { "1024x1024".into() }

/// POST /aistudio/image — картинка Pollinations (без ключа). Возвращаем прямой URL.
pub async fn image(
    _auth: AuthUser, _state: State<AppState>, Json(req): Json<ImageReq>,
) -> impl IntoResponse {
    use base64::Engine as _;
    let seed: u32 = rand::random();
    let prompt_b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(req.prompt.as_bytes());
    let url = format!(
        "https://image.pollinations.ai/prompt/{}.jpg?width={}&height={}&seed={}&nologo=true",
        prompt_b64,
        req.size.split('x').next().unwrap_or("1024"),
        req.size.split('x').nth(1).unwrap_or("1024"),
        seed
    );
    Json(json!({ "url": url, "prompt": req.prompt, "size": req.size }))
}

// ── Текст-ИИ: цепочка провайдеров (как в v0.1) ────────────────

#[derive(Deserialize)]
pub struct TextReq {
    pub text: String,
    #[serde(default = "default_style")] pub style: String,
}
fn default_style() -> String { "article".into() }

fn style_prompt(style: &str) -> String {
    match style {
        "post" => "Перепиши текст как короткий живой пост для мессенджера. Сохрани смысл, убери воду.".into(),
        "rewrite" => "Перепиши текст своими словами, улучшив стиль и читаемость.".into(),
        _ => "Структурируй текст в читаемую статью: заголовок, абзацы, при необходимости списки. Markdown.".into(),
    }
}

/// Один вызов chat-completions.
async fn chat_completion(
    url: &str, key: &str, model: &str, system: &str, user: &str,
    proxy: Option<&str>, extra_headers: &[(&str, String)],
) -> anyhow::Result<String> {
    let mut builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(90));
    if let Some(p) = proxy {
        builder = builder.proxy(reqwest::Proxy::all(p)?);
    }
    let client = builder.build()?;
    let mut req = client.post(url)
        .bearer_auth(key)
        .json(&json!({
            "model": model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}
            ]
        }));
    for (k, v) in extra_headers {
        req = req.header(*k, v);
    }
    let resp = req.send().await?.error_for_status()?;
    let v: serde_json::Value = resp.json().await?;
    Ok(v["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string())
}

/// POST /aistudio/text — структурирование текста через цепочку ИИ.
pub async fn text(
    _auth: AuthUser, State(state): State<AppState>, Json(req): Json<TextReq>,
) -> impl IntoResponse {
    let system = style_prompt(&req.style);
    let user = format!("Текст:\n\n{}", req.text);
    let proxy = state.config.ai_proxy_url.as_deref();

    // 1. OpenRouter (бесплатный nemotron)
    if let Some(key) = state.config.openrouter_key.as_deref() {
        let r = chat_completion(
            "https://openrouter.ai/api/v1/chat/completions", key,
            "nvidia/nemotron-nvidia-9b-v2:free", &system, &user, proxy,
            &[("HTTP-Referer", "https://cipherchat.ru".into()),
              ("X-Title", "CipherChat".into())],
        ).await;
        match r {
            Ok(t) if !t.trim().is_empty() => {
                return (axum::http::StatusCode::OK, Json(json!({"text": t, "provider": "openrouter"}))).into_response();
            }
            other => tracing::warn!("openrouter failed: {other:?}"),
        }
    }
    // 2. Mistral
    if let Some(key) = state.config.mistral_key.as_deref() {
        let r = chat_completion(
            "https://api.mistral.ai/v1/chat/completions", key,
            "mistral-small-latest", &system, &user, proxy, &[],
        ).await;
        match r {
            Ok(t) if !t.trim().is_empty() => {
                return (axum::http::StatusCode::OK, Json(json!({"text": t, "provider": "mistral"}))).into_response();
            }
            other => tracing::warn!("mistral failed: {other:?}"),
        }
    }
    // 3. xAI Grok
    if let Some(key) = state.config.xai_key.as_deref() {
        let r = chat_completion(
            "https://api.x.ai/v1/chat/completions", key,
            "grok-3-mini", &system, &user, proxy, &[],
        ).await;
        match r {
            Ok(t) if !t.trim().is_empty() => {
                return (axum::http::StatusCode::OK, Json(json!({"text": t, "provider": "xai"}))).into_response();
            }
            other => tracing::warn!("xai failed: {other:?}"),
        }
    }
    (axum::http::StatusCode::BAD_GATEWAY,
     Json(json!({"error": "все LLM-провайдеры недоступны"}))).into_response()
}

// ── HTML-парсинг (без DOM, как в v0.1) ────────────────────────

fn strip_tags(s: &str) -> String {
    let mut in_tag = false;
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    // декодируем базовые сущности
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn extract_tag(html: &str, open: &str, close: &str) -> Option<String> {
    let a = html.find(open)? + open.len();
    let b = html[a..].find(close)? + a;
    Some(strip_tags(&html[a..b]).trim().to_string())
}

fn extract_meta(html: &str, attr: &str, name: &str) -> Option<String> {
    let marker = format!("{attr}=\"{name}\"");
    let pos = html.find(&marker)?;
    let rest = &html[pos..pos + 600.min(html.len() - pos)];
    let content = "content=\"";
    let a = rest.find(content)? + content.len();
    let b = rest[a..].find('"')? + a;
    Some(rest[a..b].to_string())
}

fn extract_paragraphs(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(a) = rest.find("<p") {
        let after = &rest[a..];
        let Some(gt) = after.find('>') else { break };
        let body = &after[gt + 1..];
        let Some(end) = body.find("</p>") else { break };
        let text = strip_tags(&body[..end]).trim().to_string();
        if text.len() > 40 && !text.starts_with("http") {
            out.push(text);
        }
        rest = &body[end + 4..];
    }
    out
}

async fn download_image(state: &AppState, url: &str) -> Option<String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build().ok()?;
    let data = client.get(url).send().await.ok()?.bytes().await.ok()?;
    if data.len() > 8 * 1024 * 1024 {
        return None;
    }
    let hash = hex(&Sha256::digest(&data)[..8]);
    let ext = if data.starts_with(&[0x89, b'P']) { ".png" } else { ".jpg" };
    let name = format!("{hash}{ext}");
    let dir = std::path::Path::new(&state.config.uploads_dir);
    std::fs::create_dir_all(dir).ok();
    let path = dir.join(&name);
    if !path.exists() {
        std::fs::write(&path, &data).ok();
    }
    Some(format!("/uploads/{name}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[allow(unused)]
fn _uuid_unreferenced() -> Uuid {
    Uuid::nil()
}
