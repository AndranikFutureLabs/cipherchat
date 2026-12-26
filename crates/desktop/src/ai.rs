//! AI Studio (egui): статья по ссылке → markdown, картинки Pollinations, текст-ИИ.

use egui::{Color32, RichText};
use serde_json::json;

#[derive(PartialEq)]
pub enum AiTab {
    Article,
    Image,
    Text,
}

pub struct AiStudio {
    pub tab: AiTab,
    pub url: String,
    pub prompt: String,
    pub size: String,
    pub input_text: String,
    pub style: String,
    pub result: String,
    pub image_url: String,
    pub busy: bool,
    pub error: String,
    /// Кэш отрисовки markdown (картинки, стили).
    pub md_cache: egui_commonmark::CommonMarkCache,
    /// Показывать исходный markdown (переключатель).
    pub show_source: bool,
    /// Нажали «К чатам».
    pub back: bool,
}

impl Default for AiStudio {
    fn default() -> Self {
        Self {
            tab: AiTab::Article,
            url: String::new(),
            prompt: String::new(),
            size: "1024x1024".into(),
            input_text: String::new(),
            style: "article".into(),
            result: String::new(),
            image_url: String::new(),
            busy: false,
            error: String::new(),
            md_cache: Default::default(),
            show_source: false,
            back: false,
        }
    }
}

impl AiStudio {
    /// Рисует экран; возвращает запрос к API (kind, body), если нажали кнопку.
    pub fn ui(&mut self, ctx: &egui::Context) -> Option<(&'static str, serde_json::Value)> {
        egui::TopBottomPanel::top("ai_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("✨ AI Studio").size(18.0).strong());
                ui.separator();
                ui.selectable_value(&mut self.tab, AiTab::Article, "🔗 Статья по ссылке");
                ui.selectable_value(&mut self.tab, AiTab::Image, "🎨 Картинка");
                ui.selectable_value(&mut self.tab, AiTab::Text, "📝 Текст-ИИ");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("◀ К чатам").clicked() {
                        self.back = true;
                    }
                });
            });
        });
        let mut req: Option<(&'static str, serde_json::Value)> = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            match self.tab {
                AiTab::Article => {
                    ui.horizontal(|ui| {
                        ui.label("URL статьи:");
                        ui.add(egui::TextEdit::singleline(&mut self.url)
                            .hint_text("https://…").desired_width(ui.available_width() - 90.0));
                        if ui.add_enabled(!self.busy && !self.url.is_empty(), egui::Button::new("→ Пост"))
                            .clicked()
                        {
                            self.busy = true;
                            self.error.clear();
                            req = Some(("article", json!({ "url": self.url.clone() })));
                        }
                    });
                }
                AiTab::Image => {
                    ui.horizontal(|ui| {
                        ui.label("Промт:");
                        ui.add(egui::TextEdit::singleline(&mut self.prompt)
                            .hint_text("что нарисовать").desired_width(ui.available_width() - 160.0));
                        egui::ComboBox::from_label("Размер")
                            .selected_text(&self.size)
                            .show_ui(ui, |ui| {
                                for s in ["1024x1024", "1792x1024", "1024x1792"] {
                                    ui.selectable_value(&mut self.size, s.to_string(), s);
                                }
                            });
                        if ui.add_enabled(!self.busy && !self.prompt.is_empty(), egui::Button::new("🎨 Генерировать"))
                            .clicked()
                        {
                            self.busy = true;
                            self.error.clear();
                            req = Some(("image", json!({ "prompt": self.prompt.clone(), "size": self.size.clone() })));
                        }
                    });
                    if !self.image_url.is_empty() {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(&self.image_url).small().color(Color32::LIGHT_BLUE));
                    }
                }
                AiTab::Text => {
                    ui.horizontal(|ui| {
                        ui.label("Стиль:");
                        egui::ComboBox::from_label("")
                            .selected_text(match self.style.as_str() {
                                "post" => "Пост",
                                "rewrite" => "Переписать",
                                _ => "Статья",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.style, "article".into(), "Статья");
                                ui.selectable_value(&mut self.style, "post".into(), "Пост");
                                ui.selectable_value(&mut self.style, "rewrite".into(), "Переписать");
                            });
                        if ui.add_enabled(!self.busy && !self.input_text.is_empty(),
                            egui::Button::new("✨ Обработать")).clicked()
                        {
                            self.busy = true;
                            self.error.clear();
                            req = Some(("text", json!({
                                "text": self.input_text.clone(),
                                "style": self.style.clone(),
                            })));
                        }
                    });
                    ui.add(egui::TextEdit::multiline(&mut self.input_text)
                        .hint_text("Вставь текст для обработки…")
                        .desired_rows(8).desired_width(ui.available_width()));
                }
            }
            ui.separator();
            if self.busy {
                ui.spinner();
            }
            if !self.error.is_empty() {
                ui.label(egui::RichText::new(&self.error).color(Color32::RED));
            }
            if !self.result.is_empty() {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Пост (Markdown):").strong());
                    if ui.small_button(self.show_source.then(|| "👁 Красиво").unwrap_or("📝 Исходник")).clicked() {
                        self.show_source = !self.show_source;
                    }
                    if ui.small_button("📋 Копировать").clicked() {
                        ui.output_mut(|o| o.copied_text = self.result.clone());
                    }
                });
                if self.show_source {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut self.result)
                            .desired_rows(16).desired_width(ui.available_width()));
                    });
                } else {
                    // Красивый markdown-вывод (как в старом приложении).
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui_commonmark::CommonMarkViewer::new()
                            .show(ui, &mut self.md_cache, &self.result);
                    });
                }
            }
        });
        req
    }
}
