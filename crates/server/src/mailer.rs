//! Отправка кодов входа по email (lettre SMTP). В DEV_MODE код не шлём.

use crate::config::Config;
use anyhow::Result;

pub async fn send_code_email(config: &Config, to: &str, code: &str, purpose: &str) -> Result<()> {
    if config.dev_mode || config.smtp_host.is_none() {
        tracing::info!("[DEV] Код {purpose} для {to}: {code}");
        return Ok(());
    }
    use lettre::message::Mailbox;
    use lettre::transport::smtp::authentication::Credentials;
    use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

    let host = config.smtp_host.clone().unwrap();
    // From: псевдоним "CipherChat" + реальный адрес (Яндекс требует совпадения логина).
    let raw_from = &config.smtp_from;
    let email_part = raw_from
        .trim()
        .trim_start_matches(|c| c != '<')
        .trim() // содержимое <…> либо весь адрес
        .trim_matches('<')
        .to_string();
    let email_part = email_part.split('>').next().unwrap_or(&email_part).trim().to_string();
    let mailbox = lettre::message::Mailbox::new(
        Some("CipherChat".to_string()),
        email_part.parse().map_err(|e| anyhow::anyhow!("bad from addr '{email_part}': {e}"))?,
    );
    let email = Message::builder()
        .from(mailbox)
        .to(to.parse()?)
        .subject("CipherChat — код входа")
        .body(format!("Ваш код: {code}\n\nДействует {} минут.", config.code_expire_minutes))?;
    let creds = config.smtp_user.clone().map(|u| {
        lettre::transport::smtp::authentication::Credentials::new(u, config.smtp_pass.clone().unwrap_or_default())
    });
    // 587 = STARTTLS; другой порт = неявная TLS-обёртка (465 напрямую или socat-прокси).
    use lettre::transport::smtp::client::Tls;
    use lettre::transport::smtp::client::TlsParameters;
    // TLS-имя сертификата может отличаться от адреса подключения (IP-прокси):
    // TCP идём на smtp_host, TLS проверяем/предъявляем как smtp.yandex.ru.
    let tls_name = std::env::var("SMTP_TLS_NAME").unwrap_or_else(|_| host.clone());
    let tls_params = TlsParameters::new(tls_name.clone())?;
    let (port, tls) = if config.smtp_port == 587 {
        (587u16, Tls::Required(tls_params))
    } else {
        (config.smtp_port, Tls::Wrapper(tls_params))
    };
    let mut b = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host)
        .port(port)
        .tls(tls);
    if let Some(cr) = creds {
        b = b.credentials(cr);
    }
    let mailer = b.build();
    mailer.send(email).await?;
    Ok(())
}
