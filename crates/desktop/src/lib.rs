//! Библиотека клиента: REST API, WS, приложение, remote-доступ, AI Studio, звонки.
pub mod ai;
pub mod api;
pub mod app;
#[cfg(target_os = "android")]
pub mod android;
pub mod audio;
pub mod call;
pub mod remote;
pub mod rhost;
pub mod ws;
