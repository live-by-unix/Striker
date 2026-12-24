use super::accounts_view;
use super::composer;
use super::contacts_view;
use super::list;
use super::reader;
use super::settings_view;
use super::sidebar;
use super::{Msg, StrikerApp, View};
use crate::ui::theme::Palette;
use iced::widget::{column, container, row, text, Space};
use iced::{Element, Length};

impl StrikerApp {
    pub fn view(&self) -> Element<'_, Msg> {
        let p = self.palette();
        let sidebar = sidebar::view(self, p);
        let content = match &self.view {
            View::Settings => settings_view::view(self, p),
            View::AddAccount => accounts_view::view(self, p),
            View::Contacts => contacts_view::view(self, p),
            _ => self.mail_view(p),
        };

        let mut root = column![
            row![sidebar, content].height(Length::Fill),
            self.status_bar(p)
        ]
        .spacing(0);

        if self.composer.visible {
            root = root.push(composer::view(self, p));
        }

        container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_: &iced::Theme| container::Style {
                background: Some(iced::Background::Color(p.bg)),
                ..Default::default()
            })
            .into()
    }

    fn mail_view(&self, p: Palette) -> Element<'_, Msg> {
        let list = list::view(self, p);
        let reader = if self.selected_message.is_some() || !self.thread.is_empty() {
            reader::view(self, p)
        } else {
            container(
                column![
                    text("Select a message").size(16).color(p.fg_dim),
                    Space::new(0.0, 0.0).height(8),
                    text("or compose a new one with the button above.")
                        .size(13)
                        .color(p.fg_dim),
                ]
                .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_: &iced::Theme| container::Style {
                background: Some(iced::Background::Color(p.bg_alt)),
                ..Default::default()
            })
            .into()
        };

        row![list, reader].height(Length::Fill).into()
    }

    fn status_bar(&self, p: Palette) -> Element<'_, Msg> {
        let sync_state = if self.syncing {
            "Syncing…".to_string()
        } else if let Some(t) = &self.last_sync {
            match chrono::DateTime::parse_from_rfc3339(t) {
                Ok(d) => format!(
                    "Last sync {}",
                    d.with_timezone(&chrono::Local).format("%H:%M:%S")
                ),
                Err(_) => "Idle".to_string(),
            }
        } else {
            "Idle".to_string()
        };
        container(
            row![
                text(self.status.clone()).size(12).color(p.fg_dim),
                Space::new(0.0, 0.0).width(Length::Fill),
                text(sync_state).size(12).color(p.fg_dim),
            ]
            .padding([4, 12]),
        )
        .width(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg_alt)),
            border: iced::Border {
                color: p.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
    }
}
