use super::{Msg, StrikerApp, View};
use crate::accounts::providers;
use crate::ui::theme::Palette;
use iced::widget::{
    button, column, container, pick_list, row, scrollable, text, text_input, Space,
};
use iced::{Element, Length};

pub fn view(app: &StrikerApp, p: Palette) -> Element<'_, Msg> {
    let f = &app.account_form;
    let mut page = column![]
        .spacing(12)
        .padding(24)
        .width(Length::Fill)
        .max_width(720);

    page = page.push(row![
        button(text("← Back").size(13))
            .on_press(Msg::Select(View::UnifiedInbox))
            .padding([6, 12]),
        Space::new(0.0, 0.0).width(12),
        text("Add Email Account").size(20).color(p.fg),
    ]);

    // Provider quick-select.
    let preset_names: Vec<&str> = providers::presets().iter().map(|p| p.name).collect();
    let preset_selected = f.provider.as_deref();
    page = page.push(
        column![
            text("Provider").size(12).color(p.fg_dim),
            pick_list(preset_names.clone(), preset_selected, |name| {
                Msg::AccountProviderSelected(name.to_string())
            })
            .text_size(13)
            .padding(8),
            if let Some(sel) = preset_selected {
                providers::presets()
                    .iter()
                    .find(|p| p.name == sel)
                    .map(|pr| text(pr.notes).size(11).color(p.fg_dim))
                    .unwrap_or_else(|| text("").size(11).color(p.fg_dim))
            } else {
                text("").size(11).color(p.fg_dim)
            },
        ]
        .spacing(4),
    );

    page = page.push(field("Email address", &f.email, "email", p));
    page = page.push(field("Display name", &f.display_name, "display_name", p));

    // Protocol picker.
    let protocols = vec!["imap", "jmap"];
    page = page.push(
        row![
            text("Protocol")
                .size(12)
                .color(p.fg_dim)
                .width(Length::Fixed(160.0)),
            pick_list(protocols, Some(f.protocol.as_str()), |v| {
                Msg::AccountFormField {
                    field: "protocol",
                    value: v.to_string(),
                }
            })
            .text_size(13)
            .padding(6),
        ]
        .spacing(8),
    );

    // Incoming server.
    page = page.push(text("Incoming (IMAP/JMAP)").size(13).color(p.accent));
    page = page.push(field("Host", &f.incoming_host, "incoming_host", p));
    page = page.push(
        row![
            field("Port", &f.incoming_port, "incoming_port", p),
            col2("TLS", tls_pick(&f.incoming_tls, "incoming_tls", p), p),
        ]
        .spacing(12),
    );

    // Outgoing server.
    page = page.push(text("Outgoing (SMTP)").size(13).color(p.accent));
    page = page.push(field("Host", &f.outgoing_host, "outgoing_host", p));
    page = page.push(
        row![
            field("Port", &f.outgoing_port, "outgoing_port", p),
            col2("TLS", tls_pick(&f.outgoing_tls, "outgoing_tls", p), p),
        ]
        .spacing(12),
    );

    // Auth.
    page = page.push(text("Authentication").size(13).color(p.accent));
    let auth_methods = vec!["password", "oauth2", "none"];
    page = page.push(
        row![
            text("Method")
                .size(12)
                .color(p.fg_dim)
                .width(Length::Fixed(160.0)),
            pick_list(auth_methods, Some(f.auth_method.as_str()), |v| {
                Msg::AccountFormField {
                    field: "auth_method",
                    value: v.to_string(),
                }
            })
            .text_size(13)
            .padding(6),
        ]
        .spacing(8),
    );
    page = page.push(field("Username", &f.username, "username", p));

    if f.auth_method == "password" {
        page = page.push(field("Password / app password", &f.password, "password", p));
    }
    if f.protocol == "jmap" {
        page = page.push(field("JMAP API token", &f.jmap_token, "jmap_token", p));
    }
    if f.auth_method == "oauth2" {
        page = page.push(
            text("OAuth2 requires a registered OAuth application. Striker ships no client IDs; see docs/accounts.md for provider setup.").size(11).color(p.fg_dim),
        );
    }

    page = page.push(Space::new(0.0, 0.0).height(8));
    page = page.push(row![
        button(text("Add Account").size(14))
            .on_press(Msg::AccountSubmit)
            .padding([10, 24])
            .style(move |_: &iced::Theme, _s| button::Style {
                background: Some(iced::Background::Color(p.accent)),
                text_color: p.accent_fg,
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: 6.0.into()
                },
                ..Default::default()
            }),
        Space::new(0.0, 0.0).width(12),
        button(text("Cancel").size(13))
            .on_press(Msg::Select(View::UnifiedInbox))
            .padding([8, 16]),
    ]);
    page = page.push(Space::new(0.0, 0.0).height(40));

    container(scrollable(page).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg)),
            ..Default::default()
        })
        .into()
}

fn col2<'a>(label: &'static str, inner: Element<'a, Msg>, p: Palette) -> Element<'a, Msg> {
    column![text(label).size(12).color(p.fg_dim), inner]
        .spacing(4)
        .into()
}

fn field<'a>(label: &str, value: &'a str, key: &'static str, p: Palette) -> Element<'a, Msg> {
    row![
        text(label.to_string())
            .size(12)
            .color(p.fg_dim)
            .width(Length::Fixed(160.0)),
        text_input("", value)
            .on_input(move |v| Msg::AccountFormField {
                field: key,
                value: v
            })
            .padding(8)
            .size(13),
    ]
    .spacing(8)
    .into()
}

fn tls_pick<'a>(current: &'a str, key: &'static str, _p: Palette) -> Element<'a, Msg> {
    let opts = vec!["implicit", "starttls", "none"];
    iced::widget::pick_list(opts, Some(current), move |v| Msg::AccountFormField {
        field: key,
        value: v.to_string(),
    })
    .text_size(13)
    .padding(6)
    .into()
}
