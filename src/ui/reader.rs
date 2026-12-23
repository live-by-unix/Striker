use super::{Msg, StrikerApp};
use crate::email::model::Message;
use crate::ui::theme::Palette;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Element, Length};

pub fn view(app: &StrikerApp, p: Palette) -> Element<'_, Msg> {
    let mut pane = column![]
        .spacing(0)
        .height(Length::Fill)
        .width(Length::Fill);

    // Toolbar.
    pane = pane.push(
        container(
            row![
                tool_btn("← Back", Msg::ClearSelection, p),
                Space::new(0.0, 0.0).width(8),
                tool_btn("Reply", reply_msg(app, false), p),
                tool_btn("Reply All", reply_msg(app, true), p),
                tool_btn("Forward", Msg::ComposeForward, p),
                Space::new(0.0, 0.0).width(8),
                tool_btn("Archive", archive_msg(app), p),
                tool_btn("Trash", trash_msg(app), p),
                tool_btn(
                    if app
                        .selected_message
                        .as_ref()
                        .map(|m| m.is_read)
                        .unwrap_or(false)
                    {
                        "Mark Unread"
                    } else {
                        "Mark Read"
                    },
                    toggle_read_msg(app),
                    p,
                ),
                tool_btn(
                    if app
                        .selected_message
                        .as_ref()
                        .map(|m| m.is_starred)
                        .unwrap_or(false)
                    {
                        "★"
                    } else {
                        "☆"
                    },
                    toggle_star_msg(app),
                    p,
                ),
                Space::new(0.0, 0.0).width(Length::Fill),
            ]
            .spacing(4)
            .padding([8, 12]),
        )
        .width(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg_alt)),
            border: iced::Border {
                color: p.border,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        }),
    );

    let body = scrollable(
        column![app.thread_view(p), app.attachments_view(p)]
            .spacing(12)
            .padding(16),
    )
    .height(Length::Fill);

    pane.push(body).into()
}

impl StrikerApp {
    fn thread_view(&self, p: Palette) -> Element<'static, Msg> {
        let mut col = column![].spacing(12);
        for m in &self.thread {
            col = col.push(message_card(m, self, p));
        }
        if self.thread.is_empty() {
            if let Some(m) = &self.selected_message {
                col = col.push(message_card(m, self, p));
            }
        }
        col.into()
    }

    fn attachments_view(&self, p: Palette) -> Element<'static, Msg> {
        if self.attachments.is_empty() {
            return Space::new(0.0, 0.0).into();
        }
        let mut col = column![text("Attachments").size(13).color(p.fg_dim)].spacing(4);
        for a in &self.attachments {
            let id = a.id.clone().unwrap_or_default();
            col = col.push(
                button(
                    row![
                        text("📎").size(12),
                        text(format!("{} ({})", a.filename, format_size(a.size)))
                            .size(12)
                            .color(p.accent),
                    ]
                    .spacing(6),
                )
                .on_press(Msg::OpenAttachment(id))
                .padding([4, 8])
                .style(move |_: &iced::Theme, s| button::Style {
                    background: if matches!(s, button::Status::Hovered) {
                        Some(iced::Background::Color(p.bg_hover))
                    } else {
                        None
                    },
                    text_color: p.accent,
                    ..Default::default()
                }),
            );
        }
        container(col)
            .padding(10)
            .style(move |_: &iced::Theme| container::Style {
                background: Some(iced::Background::Color(p.bg_alt)),
                border: iced::Border {
                    color: p.border,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            })
            .into()
    }
}

fn message_card(m: &Message, app: &StrikerApp, p: Palette) -> Element<'static, Msg> {
    let mut card = column![].spacing(8).padding(14);

    // Header block.
    let cc_line: Element<'static, Msg> = if !m.cc.is_empty() {
        row![text(format!(
            "Cc: {}",
            m.cc.iter()
                .map(|a| a.display())
                .collect::<Vec<_>>()
                .join(", ")
        ))
        .size(12)
        .color(p.fg_dim)]
        .into()
    } else {
        Space::new(0.0, 0.0).into()
    };
    card = card.push(
        column![
            row![
                text(m.sender_display()).size(15).color(p.fg),
                Space::new(0.0, 0.0).width(Length::Fill),
                text(m.display_date()).size(12).color(p.fg_dim),
            ],
            row![text(format!(
                "To: {}",
                m.to.iter()
                    .map(|a| a.display())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
            .size(12)
            .color(p.fg_dim),],
            cc_line,
            row![text(format!("Subject: {}", m.subject)).size(14).color(p.fg)],
        ]
        .spacing(4),
    );

    // Body.
    let body_el: Element<'static, Msg> = if let Some(html) = &m.body_html {
        let sanitized = crate::security::sanitize_html(html, app.settings.block_remote_images);
        if !sanitized.remote_urls.is_empty() && app.remote_images_blocked.is_empty() {
            // Show notice with option to load images.
            column![
                button(
                    text(format!(
                        "{} remote image(s) blocked — click to load",
                        sanitized.remote_urls.len()
                    ))
                    .size(12)
                    .color(p.accent)
                )
                .on_press(Msg::LoadRemoteImages)
                .padding([4, 8]),
                text(crate::email::model::strip_html_basic(&sanitized.html))
                    .size(app.settings.font_size as f32)
                    .color(p.fg),
            ]
            .spacing(8)
            .into()
        } else {
            text(crate::email::model::strip_html_basic(&sanitized.html))
                .size(app.settings.font_size as f32)
                .color(p.fg)
                .into()
        }
    } else if let Some(txt) = &m.body_text {
        text(txt.clone())
            .size(app.settings.font_size as f32)
            .color(p.fg)
            .into()
    } else {
        text("(no content)").size(12).color(p.fg_dim).into()
    };
    card = card.push(body_el);

    // Links section for HTML messages.
    if let Some(html) = &m.body_html {
        let links = crate::security::extract_links(html);
        if !links.is_empty() && links.len() <= 30 {
            let mut lcol = column![text("Links").size(12).color(p.fg_dim)].spacing(2);
            for l in links.iter().take(15) {
                let url = l.clone();
                lcol = lcol.push(
                    button(text(l.clone()).size(11).color(p.accent))
                        .on_press(Msg::OpenLink(url))
                        .padding(0),
                );
            }
            card = card.push(container(lcol).padding([8, 0]));
        }
    }

    container(card)
        .width(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg_alt)),
            border: iced::Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn tool_btn(label: &'static str, on_press: Msg, p: Palette) -> Element<'static, Msg> {
    button(text(label).size(12))
        .on_press(on_press)
        .padding([5, 10])
        .style(move |_: &iced::Theme, s| button::Style {
            background: if matches!(s, button::Status::Hovered) {
                Some(iced::Background::Color(p.bg_hover))
            } else {
                None
            },
            border: iced::Border {
                color: p.border,
                width: 1.0,
                radius: 4.0.into(),
            },
            text_color: p.fg,
            ..Default::default()
        })
        .into()
}

fn reply_msg(_app: &StrikerApp, all: bool) -> Msg {
    let _ = all;
    Msg::ComposeReply { reply_all: all }
}

fn archive_msg(app: &StrikerApp) -> Msg {
    app.selected_message
        .as_ref()
        .map(|m| Msg::ArchiveMessage(m.id.clone()))
        .unwrap_or_else(|| Msg::Status("No message selected".into()))
}

fn trash_msg(app: &StrikerApp) -> Msg {
    app.selected_message
        .as_ref()
        .map(|m| Msg::TrashMessage(m.id.clone()))
        .unwrap_or_else(|| Msg::Status("No message selected".into()))
}

fn toggle_read_msg(app: &StrikerApp) -> Msg {
    app.selected_message
        .as_ref()
        .map(|m| Msg::ToggleRead(m.id.clone(), !m.is_read))
        .unwrap_or_else(|| Msg::Status("No message selected".into()))
}

fn toggle_star_msg(app: &StrikerApp) -> Msg {
    app.selected_message
        .as_ref()
        .map(|m| Msg::ToggleStar(m.id.clone(), m.is_starred))
        .unwrap_or_else(|| Msg::Status("No message selected".into()))
}

fn format_size(n: u64) -> String {
    if n < 1024 {
        format!("{} B", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    }
}
