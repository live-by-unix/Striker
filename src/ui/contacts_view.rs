use super::{Msg, StrikerApp};
use crate::ui::theme::Palette;
use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Element, Length};

pub fn view(app: &StrikerApp, p: Palette) -> Element<'_, Msg> {
    let mut page = column![]
        .spacing(0)
        .padding(24)
        .width(Length::Fill)
        .max_width(720);

    page = page.push(
        row![
            text("Contacts").size(22).color(p.fg),
            Space::new(0.0, 0.0).width(Length::Fill),
            text(format!("{} contacts", app.contacts.len()))
                .size(12)
                .color(p.fg_dim),
        ]
        .align_y(iced::alignment::Vertical::Center),
    );
    page = page.push(Space::new(0.0, 0.0).height(12));

    if app.contacts.is_empty() {
        page = page.push(
            container(
                column![
                    text("No contacts yet").size(14).color(p.fg_dim),
                    Space::new(0.0, 0.0).height(6),
                    text("Contacts are collected automatically as you send and receive mail.")
                        .size(12)
                        .color(p.fg_dim),
                ]
                .align_x(iced::alignment::Horizontal::Center),
            )
            .padding(40)
            .center_x(Length::Fill),
        );
    } else {
        let mut list = column![].spacing(0);
        for c in &app.contacts {
            list = list.push(
                row![
                    column![
                        text(if c.name.is_empty() {
                            c.email.clone()
                        } else {
                            c.name.clone()
                        })
                        .size(13)
                        .color(p.fg),
                        if c.name.is_empty() {
                            text("").size(11).color(p.fg_dim)
                        } else {
                            text(c.email.clone()).size(11).color(p.fg_dim)
                        },
                    ]
                    .spacing(2),
                    Space::new(0.0, 0.0).width(Length::Fill),
                    text(c.source.clone()).size(11).color(p.fg_dim),
                ]
                .padding([8, 4])
                .spacing(8),
            );
        }
        page = page.push(scrollable(list).height(Length::Fill));
    }

    container(page)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg)),
            ..Default::default()
        })
        .into()
}
