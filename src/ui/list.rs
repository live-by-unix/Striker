use super::{Msg, StrikerApp, View};
use crate::email::model::{Message, SearchHit};
use crate::email::thread::thread_messages;
use crate::ui::theme::Palette;
use iced::widget::{
    button, column, container, mouse_area, row, scrollable, text, text_input, Space,
};
use iced::{Element, Length};

pub fn view(app: &StrikerApp, p: Palette) -> Element<'_, Msg> {
    let mut pane = column![]
        .spacing(0)
        .height(Length::Fill)
        .width(Length::Fixed(340.0));

    // Header with search box.
    pane = pane.push(
        container(
            text_input("Search mail…", app.search_query.as_str())
                .on_input(Msg::SearchQueryChanged)
                .on_submit(Msg::SearchSubmit)
                .padding(8)
                .size(13),
        )
        .padding([8, 10])
        .width(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg)),
            ..Default::default()
        }),
    );

    let items: Vec<Element<'static, Msg>> = match &app.view {
        View::Search => app
            .search_results
            .iter()
            .map(|h| search_row(h, p))
            .collect(),
        View::Drafts => app
            .drafts
            .iter()
            .map(|d| {
                let subject = if d.subject.is_empty() {
                    "(no subject)"
                } else {
                    &d.subject
                };
                let to =
                    d.to.iter()
                        .map(|a| a.display())
                        .collect::<Vec<_>>()
                        .join(", ");
                row_item(
                    &format!("To: {}", to),
                    subject,
                    &d.updated_at,
                    false,
                    false,
                    false,
                    p,
                    Msg::ComposeDraft(d.id.clone()),
                )
            })
            .collect(),
        View::Outbox => app
            .outbox
            .iter()
            .map(|o| {
                let status = match o.status.as_str() {
                    "sent" => "Sent",
                    "failed" => "Failed",
                    "sending" => "Sending…",
                    _ => "Queued",
                };
                row_item(
                    &o.message
                        .to
                        .iter()
                        .map(|a| a.display())
                        .collect::<Vec<_>>()
                        .join(", "),
                    &format!("{} [{}]", o.message.subject, status),
                    "",
                    false,
                    false,
                    false,
                    p,
                    Msg::Status(format!("Outbox: {}", status)),
                )
            })
            .collect(),
        _ => {
            // Message list with optional conversation grouping.
            if app.settings.conversation_view {
                let threads = thread_messages(&app.messages);
                threads
                    .into_iter()
                    .map(|(_tid, msgs)| conversation_row(&msgs, app, p))
                    .collect()
            } else {
                app.messages
                    .iter()
                    .map(|m| message_row(m, app, p))
                    .collect()
            }
        }
    };

    if items.is_empty() {
        pane = pane.push(
            container(
                column![
                    text("No messages").size(14).color(p.fg_dim),
                    Space::new(0.0, 0.0).height(6),
                    text("Messages will appear here after syncing.")
                        .size(12)
                        .color(p.fg_dim),
                ]
                .align_x(iced::alignment::Horizontal::Center),
            )
            .padding(40)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        );
    } else {
        pane = pane.push(scrollable(column(items).spacing(0)).height(Length::Fill));
    }

    container(pane)
        .width(Length::Fixed(340.0))
        .height(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg)),
            border: iced::Border {
                color: p.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn conversation_row(msgs: &[Message], app: &StrikerApp, p: Palette) -> Element<'static, Msg> {
    let last = msgs.last().cloned();
    let Some(m) = last else {
        return Space::new(0.0, 0.0).into();
    };
    let count = msgs.len();
    let subject = crate::email::thread::thread_root_subject(&m.subject);
    let from = if count > 1 {
        format!("{} (+{})", m.sender_display(), count - 1)
    } else {
        m.sender_display()
    };
    let selected = app
        .selected_message
        .as_ref()
        .map(|s| s.thread_id == m.thread_id)
        .unwrap_or(false);
    let _ = selected;
    row_item(
        &from,
        &subject,
        &m.display_date(),
        !m.is_read,
        m.is_starred,
        m.has_attachments,
        p,
        Msg::SelectMessage(m.id.clone()),
    )
}

fn message_row(m: &Message, _app: &StrikerApp, p: Palette) -> Element<'static, Msg> {
    row_item(
        &m.sender_display(),
        &m.subject,
        &m.display_date(),
        !m.is_read,
        m.is_starred,
        m.has_attachments,
        p,
        Msg::SelectMessage(m.id.clone()),
    )
}

fn search_row(h: &SearchHit, p: Palette) -> Element<'static, Msg> {
    container(
        column![
            row![
                text(h.from.clone()).size(13).color(p.fg),
                Space::new(0.0, 0.0).width(Length::Fill),
                text(
                    h.date
                        .map(|d| d.format("%Y-%m-%d").to_string())
                        .unwrap_or_default()
                )
                .size(11)
                .color(p.fg_dim),
            ],
            text(h.subject.clone()).size(13).color(p.fg),
            text(h.snippet.clone()).size(12).color(p.fg_dim),
        ]
        .spacing(2)
        .padding([8, 10]),
    )
    .width(Length::Fill)
    .style(move |_: &iced::Theme| container::Style {
        border: iced::Border {
            color: p.border,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}

#[allow(clippy::too_many_arguments)]
fn row_item(
    from: &str,
    subject: &str,
    date: &str,
    unread: bool,
    starred: bool,
    has_att: bool,
    p: Palette,
    on_press: Msg,
) -> Element<'static, Msg> {
    let mut top = row![
        text(from.to_string())
            .size(13)
            .color(if unread { p.fg } else { p.fg_dim }),
        Space::new(0.0, 0.0).width(Length::Fill),
        text(date.to_string()).size(11).color(p.fg_dim),
    ];
    if starred {
        top = top.push(text("★").size(11).color(color_gold()));
    }
    if has_att {
        top = top.push(text("📎").size(11));
    }
    mouse_area(
        button(
            column![
                top,
                text(subject.to_string())
                    .size(13)
                    .color(if unread { p.fg } else { p.fg_dim }),
            ]
            .spacing(2)
            .padding([8, 10]),
        )
        .on_press(on_press)
        .width(Length::Fill)
        .style(move |_: &iced::Theme, s| button::Style {
            background: if matches!(s, button::Status::Hovered) {
                Some(iced::Background::Color(p.bg_hover))
            } else {
                None
            },
            border: iced::Border {
                color: p.border,
                width: 0.0,
                radius: 0.0.into(),
            },
            text_color: p.fg,
            ..Default::default()
        }),
    )
    .into()
}

fn color_gold() -> iced::Color {
    iced::Color::from_rgb8(0xd4, 0xa0, 0x17)
}
