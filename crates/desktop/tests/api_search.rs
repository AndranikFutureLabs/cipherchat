use cipherchat_desktop::api::Api;

#[tokio::test(flavor = "multi_thread")]
async fn search_via_client_api() {
    let api = Api::new("https://cipherchat.ru");
    let email = format!("citest{}@gmail.com", chrono::Utc::now().timestamp_millis());
    api.password_register(&email, "CITest", "testpass123")
        .await
        .expect("password_register");

    // ищем реального пользователя по email — как в приложении
    let res = api.search_users("optimusmaximus999@gmail.com").await.expect("search");
    println!("results: {:?}", res.iter().map(|u| u.displayName.clone()).collect::<Vec<_>>());
    assert!(!res.is_empty(), "SEARCH RETURNED NOTHING");

    // создаём direct диалог (как кнопка «💬 Диалог»)
    let peer = res[0].id;
    let chat = api.create_direct(peer).await.expect("create_direct");
    println!("chat id: {}", chat.id);
}
