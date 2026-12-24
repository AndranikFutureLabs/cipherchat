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
    let email = Message::builder()
        .from(config.smtp_from.parse()?)
        .to(to.parse()?)
        .subject("CipherChat — код входа")
        .body(format!("Ваш код: {code}\n\nДействует {} минут.", config.code_expire_minutes))?;
    let creds = config.smtp_user.clone().map(|u| {
        lettre::transport::smtp::authentication::Credentials::new(u, config.smtp_pass.clone().unwrap_or_default())
    });
    // 587 = STARTTLS; любой другой порт = неявный TLS (465 напрямую или socat-прокси).
    let mut mailer = if config.smtp_port == 587 {
        let b = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host)?;
        match creds { Some(cr) => b.credentials(cr).build(), None => b.build() }
    } else {
        let b = AsyncSmtpTransport::<Tokio1Executor>::relay(&host)?;
        match creds { Some(cr) => b.credentials(cr).build(), None => b.build() }
    };
    mailer.send(email).await?;
    Ok(())
}
