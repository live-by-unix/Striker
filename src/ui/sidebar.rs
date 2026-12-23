use super::{Msg, StrikerApp, View};
use crate::email::model::Mailbox;
use crate::ui::theme::Palette;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Element, Length};

pub fn view(app: &StrikerApp, p: Palette) -> Element<'_, Msg> {
    let mut side = column![].spacing(2).padding(8).width(Length::Fixed(230.0));

    // Header: app name + compose button.
    side = side.push(
        row![
            text("STRIKER").size(15).color(p.accent),
            Space::new(0.0, 0.0).width(Length::Fill),
            button(text("✎").size(14))
                .on_press(Msg::ComposeNew)
                .padding([4, 10])
                .style(move |_: &iced::Theme, s| button::Style {
                    background: if matches!(s, button::Status::Hovered | button::Status::Pressed) {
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
                }),
        ]
        .align_y(iced::alignment::Vertical::Center),
    );
    side = side.push(Space::new(0.0, 0.0).height(6));

    // Special folders.
    side = side.push(nav_item(
        "Unified Inbox",
        matches!(app.view, View::UnifiedInbox),
        None,
        p,
        Msg::Select(View::UnifiedInbox),
    ));
    side = side.push(nav_item(
        "Starred",
        matches!(app.view, View::Starred),
        None,
        p,
        Msg::Select(View::Starred),
    ));
    side = side.push(nav_item(
        "Drafts",
        matches!(app.view, View::Drafts),
        Some(app.drafts.len() as u32),
        p,
        Msg::Select(View::Drafts),
    ));
    side = side.push(nav_item(
        "Outbox",
        matches!(app.view, View::Outbox),
        Some(app.outbox.iter().filter(|o| o.status != "sent").count() as u32),
        p,
        Msg::Select(View::Outbox),
    ));
    side = side.push(nav_item(
        "Contacts",
        matches!(app.view, View::Contacts),
        None,
        p,
        Msg::Select(View::Contacts),
    ));

    side = side.push(Space::new(0.0, 0.0).height(8));
    side = side.push(container(text("ACCOUNTS").size(11).color(p.fg_dim)).padding([2, 8]));

    // Per-account mailboxes.
    for account in &app.accounts {
        let boxes: Vec<&Mailbox> = app
            .mailboxes
            .iter()
            .filter(|m| m.account_id == account.id)
            .collect();
        side = side.push(
            container(
                row![
                    text(account.name.clone()).size(12).color(p.fg_dim),
                    Space::new(0.0, 0.0).width(Length::Fill),
                    button(text("⚙").size(11))
                        .on_press(Msg::Select(View::Settings))
                        .padding(2),
                ]
                .align_y(iced::alignment::Vertical::Center),
            )
            .padding([4, 8]),
        );
        // Role-ordered: inbox, drafts, sent, archive, spam, trash, then rest.
        let mut ordered: Vec<&&Mailbox> = boxes.iter().collect();
        ordered.sort_by_key(|b| role_order(b.role.as_deref().unwrap_or("")));
        for mb in ordered {
            let selected = matches!(&app.view, View::Mailbox(id) if id == &mb.id);
            let label = format!("  {}", mb.name);
            side = side.push(nav_item(
                &label,
                selected,
                if mb.unread_count > 0 {
                    Some(mb.unread_count)
                } else {
                    None
                },
                p,
                Msg::Select(View::Mailbox(mb.id.clone())),
            ));
        }
    }

    side = side.push(Space::new(0.0, 0.0).height(Length::Fill));

    side = side.push(row![
        button(text("Add Account").size(12))
            .on_press(Msg::Select(View::AddAccount))
            .padding([6, 10])
            .style(move |_: &iced::Theme, s| button::Style {
                background: if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                    Some(iced::Background::Color(p.bg_hover))
                } else {
                    None
                },
                border: iced::Border {
                    color: p.border,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                text_color: p.accent,
                ..Default::default()
            }),
        Space::new(0.0, 0.0).width(Length::Fill),
        button(text("⚙").size(13))
            .on_press(Msg::Select(View::Settings))
            .padding([4, 8])
            .style(move |_: &iced::Theme, _| button::Style {
                text_color: p.fg_dim,
                ..Default::default()
            }),
    ]);

    container(scrollable(side).height(Length::Fill))
        .width(Length::Fixed(230.0))
        .height(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg_alt)),
            border: iced::Border {
                color: p.border,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn role_order(role: &str) -> u8 {
    match role {
        "inbox" => 0,
        "drafts" => 1,
        "sent" => 2,
        "archive" => 3,
        "spam" => 4,
        "trash" => 5,
        _ => 6,
    }
}

fn nav_item(
    label: &str,
    selected: bool,
    badge: Option<u32>,
    p: Palette,
    on_press: Msg,
) -> Element<'static, Msg> {
    let mut content =
        row![text(label.to_string()).size(13)].align_y(iced::alignment::Vertical::Center);
    if let Some(n) = badge {
        content = content.push(
            container(text(n.to_string()).size(10).color(p.accent_fg))
                .padding([1, 6])
                .style(move |_: &iced::Theme| container::Style {
                    background: Some(iced::Background::Color(p.accent)),
                    border: iced::Border {
                        radius: 8.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        );
    }
    button(content)
        .on_press(on_press)
        .padding([5, 8])
        .width(Length::Fill)
        .style(move |_: &iced::Theme, s| {
            let bg = if selected {
                Some(iced::Background::Color(p.bg_selected))
            } else if matches!(s, button::Status::Hovered) {
                Some(iced::Background::Color(p.bg_hover))
            } else {
                None
            };
            button::Style {
                background: bg,
                text_color: p.fg,
                border: iced::Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .into()
}
