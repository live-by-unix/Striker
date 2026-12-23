use super::{ComposeField, Msg, StrikerApp};
use crate::ui::theme::{pad, Palette};
use iced::widget::{
    button, column, container, row, scrollable, text, text_editor, text_input, Space,
};
use iced::{Element, Length};

pub fn view(app: &StrikerApp, p: Palette) -> Element<'_, Msg> {
    let c = &app.composer;

    let field = |label: &'static str, value: &str, f: ComposeField| {
        row![
            text(label)
                .size(12)
                .color(p.fg_dim)
                .width(Length::Fixed(50.0)),
            text_input("", value)
                .on_input(move |v| Msg::ComposerField { field: f, value: v })
                .padding(6)
                .size(13),
        ]
        .spacing(8)
    };

    let mut form = column![
        field("To", &c.to, ComposeField::To),
        field("Cc", &c.cc, ComposeField::Cc),
        field("Bcc", &c.bcc, ComposeField::Bcc),
        field("Subject", &c.subject, ComposeField::Subject),
    ]
    .spacing(6);

    // Identity picker.
    let identities = app.identities.clone();
    if identities.len() > 1 {
        let options: Vec<String> = identities.iter().map(|i| i.email.clone()).collect();
        let selected = identities
            .iter()
            .find(|i| Some(&i.id) == c.identity_id.as_ref())
            .or_else(|| identities.iter().find(|i| i.is_default))
            .map(|i| i.email.clone());
        form = form.push(
            row![
                text("From")
                    .size(12)
                    .color(p.fg_dim)
                    .width(Length::Fixed(50.0)),
                iced::widget::pick_list(options, selected, |email| {
                    Msg::ComposerIdentity(email)
                })
                .text_size(13)
                .padding(6)
                .width(Length::Fill),
            ]
            .spacing(8),
        );
    }

    // HTML mode toggle.
    let toolbar = row![
        button(
            text(if c.html_mode {
                "Switch to plain text"
            } else {
                "Switch to HTML"
            })
            .size(12)
        )
        .on_press(Msg::ComposerToggleHtml)
        .padding([4, 10]),
        Space::new(0.0, 0.0).width(Length::Fill),
    ];

    let editor = text_editor(&app.body_editor)
        .placeholder("Write your message…")
        .on_action(Msg::ComposerEdit)
        .size(14)
        .style(move |_: &iced::Theme, _s| text_editor::Style {
            background: iced::Background::Color(p.bg_alt),
            border: iced::Border {
                color: p.border,
                width: 1.0,
                radius: 6.0.into(),
            },
            icon: p.fg_dim,
            placeholder: p.fg_dim,
            value: p.fg,
            selection: p.accent,
        });

    // Attachments list.
    let mut att_col = column![].spacing(4);
    for (i, a) in c.attachments.iter().enumerate() {
        att_col = att_col.push(row![
            text(format!("📎 {} ({})", a.filename, format_size(a.size)))
                .size(12)
                .color(p.fg),
            Space::new(0.0, 0.0).width(Length::Fill),
            button(text("✕").size(11))
                .on_press(Msg::ComposerRemoveAttachment(i))
                .padding(4),
        ]);
    }

    let mut root = column![
        container(
            column![
                row![
                    text("New Message").size(15).color(p.fg),
                    Space::new(0.0, 0.0).width(Length::Fill),
                    button(text("Save Draft").size(12))
                        .on_press(Msg::ComposerSaveDraft)
                        .padding([5, 12]),
                    button(text("Send").size(12))
                        .on_press(Msg::ComposerSend)
                        .padding([5, 14])
                        .style(move |_: &iced::Theme, _s| button::Style {
                            background: Some(iced::Background::Color(p.accent)),
                            text_color: p.accent_fg,
                            border: iced::Border {
                                color: iced::Color::TRANSPARENT,
                                width: 0.0,
                                radius: 4.0.into()
                            },
                            ..Default::default()
                        }),
                    button(text("✕").size(14))
                        .on_press(Msg::ComposerClose)
                        .padding([4, 10]),
                ]
                .spacing(8),
                form,
                toolbar,
                att_col,
            ]
            .spacing(10)
            .padding(14),
        )
        .width(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg_alt)),
            border: iced::Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }),
        container(scrollable(editor).height(Length::Fixed(220.0)))
            .padding(pad(0.0, 14.0, 14.0, 14.0)),
    ]
    .spacing(0);

    root = root.push(container(
        row![
            button(text("Attach files…").size(12))
                .on_press(Msg::PickAttachments)
                .padding([4, 10])
                .style(move |_: &iced::Theme, _s| button::Style {
                    border: iced::Border {
                        color: p.border,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    text_color: p.fg,
                    ..Default::default()
                }),
            Space::new(0.0, 0.0).width(Length::Fill),
            text("Drafts autosave periodically")
                .size(11)
                .color(p.fg_dim),
        ]
        .padding(pad(0.0, 14.0, 12.0, 14.0)),
    ));

    container(root)
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(p.bg)),
            ..Default::default()
        })
        .into()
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
