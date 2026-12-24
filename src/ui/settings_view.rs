use super::{Msg, StrikerApp, View};
use crate::settings::ThemeMode;
use crate::ui::theme::{pad, Palette};
use iced::widget::{
    button, column, container, pick_list, row, scrollable, text, text_input, toggler, Space,
};
use iced::{Element, Length};

pub fn view(app: &StrikerApp, p: Palette) -> Element<'_, Msg> {
    let s = &app.settings;
    let mut page = column![].spacing(16).padding(24).width(Length::Fill);

    page = page.push(
        row![
            button(text("← Back").size(13))
                .on_press(Msg::Select(View::UnifiedInbox))
                .padding([6, 12]),
            Space::new(0.0, 0.0).width(12),
            text("Settings").size(22).color(p.fg),
        ]
        .align_y(iced::alignment::Vertical::Center),
    );

    // Appearance
    page = page.push(section("Appearance", p));
    let themes = vec![ThemeMode::Light, ThemeMode::Dark, ThemeMode::System];
    let theme_labels: Vec<(&str, ThemeMode)> = vec![
        ("Light", ThemeMode::Light),
        ("Dark", ThemeMode::Dark),
        ("System", ThemeMode::System),
    ];
    let _ = themes;
    let labels_for_picker = theme_labels.clone();
    page = page.push(
        row![
            text("Theme")
                .size(13)
                .color(p.fg)
                .width(Length::Fixed(220.0)),
            pick_list(
                theme_labels.iter().map(|(l, _)| *l).collect::<Vec<_>>(),
                theme_labels
                    .iter()
                    .find(|(_, t)| *t == s.theme)
                    .map(|(l, _)| *l),
                move |label| {
                    let t = labels_for_picker
                        .iter()
                        .find(|(l, _)| *l == label)
                        .map(|(_, t)| *t)
                        .unwrap_or(ThemeMode::System);
                    Msg::SetTheme(t)
                },
            )
            .text_size(13)
            .padding(6),
        ]
        .spacing(12),
    );
    page = page.push(
        row![
            text("Accent color")
                .size(13)
                .color(p.fg)
                .width(Length::Fixed(220.0)),
            text_input("#2f6fed", &s.accent)
                .on_input(Msg::SetAccent)
                .padding(6)
                .size(13)
                .width(Length::Fixed(140.0)),
        ]
        .spacing(12),
    );
    let sizes = vec![10u16, 12, 14, 16, 18, 20];
    page = page.push(
        row![
            text("Font size")
                .size(13)
                .color(p.fg)
                .width(Length::Fixed(220.0)),
            pick_list(sizes, Some(s.font_size), Msg::SetFontSize)
                .text_size(13)
                .padding(6),
        ]
        .spacing(12),
    );

    // Notifications
    page = page.push(section("Notifications", p));
    page = page.push(toggle_row(
        "Enable desktop notifications",
        s.notifications_enabled,
        "notifications_enabled",
        p,
    ));
    page = page.push(toggle_row(
        "Only notify when window unfocused",
        s.notify_only_when_unfocused,
        "notify_only_when_unfocused",
        p,
    ));
    page = page.push(toggle_row(
        "Hide message content in notifications",
        s.privacy_hide_snippet,
        "privacy_hide_snippet",
        p,
    ));

    // Privacy & Security
    page = page.push(section("Privacy & Security", p));
    page = page.push(toggle_row(
        "Block remote images by default",
        s.block_remote_images,
        "block_remote_images",
        p,
    ));
    page = page.push(toggle_row(
        "Ask before sending",
        s.confirm_before_send,
        "confirm_before_send",
        p,
    ));
    page = page.push(toggle_row(
        "Send read receipts",
        s.send_read_receipts,
        "send_read_receipts",
        p,
    ));

    // Composition
    page = page.push(section("Composition", p));
    page = page.push(toggle_row(
        "Autosave drafts",
        s.autosave_drafts,
        "autosave_drafts",
        p,
    ));
    page = page.push(
        row![
            text("Default signature")
                .size(13)
                .color(p.fg)
                .width(Length::Fixed(220.0)),
            text_input("Signature text", &s.default_signature)
                .on_input(|v| Msg::SetTextSetting("default_signature", v))
                .padding(6)
                .size(13),
        ]
        .spacing(12),
    );

    // Sync
    page = page.push(section("Synchronization", p));
    let intervals = vec![60u64, 120, 300, 600, 1800, 3600];
    page = page.push(
        row![
            text("Sync interval (seconds)")
                .size(13)
                .color(p.fg)
                .width(Length::Fixed(220.0)),
            pick_list(intervals, Some(s.sync_interval_secs), |v| {
                Msg::SetSyncInterval(v)
            })
            .text_size(13)
            .padding(6),
        ]
        .spacing(12),
    );
    page = page.push(toggle_row(
        "Enable IMAP IDLE",
        s.idle_enabled,
        "idle_enabled",
        p,
    ));
    page = page.push(toggle_row(
        "Download attachments automatically",
        s.download_attachments,
        "download_attachments",
        p,
    ));
    page = page.push(toggle_row(
        "Cache HTML bodies",
        s.cache_html,
        "cache_html",
        p,
    ));

    // Display
    page = page.push(section("Display", p));
    page = page.push(toggle_row(
        "Conversation view",
        s.conversation_view,
        "conversation_view",
        p,
    ));
    page = page.push(toggle_row(
        "Show snippets",
        s.show_snippets,
        "show_snippets",
        p,
    ));

    // Accounts
    page = page.push(section("Accounts", p));
    for a in &app.accounts {
        page = page.push(
            row![
                column![
                    text(a.name.clone()).size(13).color(p.fg),
                    text(a.email.clone()).size(11).color(p.fg_dim),
                ],
                Space::new(0.0, 0.0).width(Length::Fill),
                button(text("Test").size(12))
                    .on_press(Msg::AccountTest(a.id.clone()))
                    .padding([4, 10]),
                button(text("Remove").size(12).color(p.danger))
                    .on_press(Msg::AccountRemove(a.id.clone()))
                    .padding([4, 10]),
            ]
            .spacing(8),
        );
    }
    page = page.push(
        button(text("Add Account…").size(13))
            .on_press(Msg::Select(View::AddAccount))
            .padding([8, 14]),
    );

    // Misc
    page = page.push(section("General", p));
    page = page.push(toggle_row(
        "Start minimized",
        s.start_minimized,
        "start_minimized",
        p,
    ));
    page = page.push(toggle_row(
        "Check for updates",
        s.check_updates,
        "check_updates",
        p,
    ));

    page = page.push(Space::new(0.0, 0.0).height(40));

    container(scrollable(page).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg)),
            ..Default::default()
        })
        .into()
}

fn section(title: &'static str, p: Palette) -> Element<'static, Msg> {
    container(text(title).size(15).color(p.accent))
        .padding(pad(8.0, 0.0, 0.0, 0.0))
        .into()
}

fn toggle_row(
    label: &'static str,
    value: bool,
    key: &'static str,
    p: Palette,
) -> Element<'static, Msg> {
    row![
        text(label).size(13).color(p.fg).width(Length::Fixed(220.0)),
        toggler(value)
            .on_toggle(move |v| Msg::ToggleSetting(key, v))
            .size(16)
            .style(move |_: &iced::Theme, st| {
                let on = matches!(
                    st,
                    toggler::Status::Active { is_toggled: true }
                        | toggler::Status::Hovered { is_toggled: true }
                );
                toggler::Style {
                    background: if on { p.accent } else { p.bg },
                    background_border_width: 0.0,
                    background_border_color: p.border,
                    foreground: p.accent_fg,
                    foreground_border_width: 0.0,
                    foreground_border_color: p.border,
                }
            }),
    ]
    .spacing(12)
    .into()
}
