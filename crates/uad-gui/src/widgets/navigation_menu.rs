use crate::gui::{Message, View};
use crate::i18n::Lang;
use crate::theme::Theme;
pub use crate::views::about::Message as AboutMessage;
pub use crate::views::list::{List as AppsView, LoadingState as ListLoadingState};
use crate::views::settings::AppMode;
use crate::{style, widgets::text};
use iced::widget::{Space, button, container, pick_list, row, tooltip};
use iced::{Alignment, Color, Element, Font, Length, Renderer, alignment, font};
pub use uad_core::sync::Phone;
use uad_core::update::{SelfUpdateState, SelfUpdateStatus};

/// resources/assets/icons.ttf, loaded in [`crate::gui::UadGui`]
pub const ICONS: Font = Font {
    family: font::Family::Name("icomoon"),
    ..Font::DEFAULT
};

fn nav_button<'a>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    active: bool,
    padding: [u16; 2],
) -> button::Button<'a, Message, Theme, Renderer> {
    button(content)
        .padding(padding)
        .style(style::Button::Pill(active))
}

#[allow(
    clippy::too_many_lines,
    reason = "Navigation layout composes many widgets inline"
)]
pub fn nav_menu<'a>(
    device_list: &'a [Phone],
    selected_device: Option<Phone>,
    apps_view: &AppsView,
    self_update_state: &SelfUpdateState,
    active_view: View,
    lang: Lang,
    app_mode: AppMode,
) -> Element<'a, Message, Theme, Renderer> {
    let apps_refresh_btn = nav_button(
        text("\u{E900}")
            .font(ICONS)
            .size(13)
            .width(18)
            .align_x(alignment::Horizontal::Center),
        false,
        [7, 10],
    )
    .on_press(Message::RefreshButtonPressed);

    let apps_refresh_tooltip = tooltip(
        apps_refresh_btn,
        lang.pick(
            "Обновить список (Ctrl+Shift+5)",
            "Refresh apps (Ctrl+Shift+5)",
        ),
        tooltip::Position::Bottom,
    )
    .style(style::Container::Tooltip)
    .gap(4);

    let reboot_btn = nav_button(
        text(lang.pick("Перезагрузка", "Reboot")).size(13),
        false,
        [6, 12],
    )
    .on_press(Message::RebootButtonPressed);

    let reboot_btn = tooltip(
        reboot_btn,
        lang.pick(
            "Перезагрузить устройство (Ctrl+Shift+R)",
            "Reboot device (Ctrl+Shift+R)",
        ),
        tooltip::Position::Bottom,
    )
    .style(style::Container::Tooltip)
    .gap(4);

    let uad_version_text = if let Some(r) = &self_update_state.latest_release {
        match self_update_state.status {
            SelfUpdateStatus::Failed => text(format!(
                "{} {}",
                lang.pick("Ошибка обновления до", "Failed to update to"),
                r.tag_name
            )),
            SelfUpdateStatus::Checking => text(lang.pick("Проверка...", "Checking...")),
            SelfUpdateStatus::Done => text(format!(
                "{}: {} -> {}",
                lang.pick("Обновление", "Update"),
                env!("CARGO_PKG_VERSION"),
                r.tag_name
            )),
            SelfUpdateStatus::Updating => text(lang.pick("Обновление...", "Updating...")),
        }
    } else {
        text(format!("v{}", env!("CARGO_PKG_VERSION"))).style(style::Text::Commentary)
    };

    let update_btn = if self_update_state.latest_release.is_some() {
        nav_button(
            text(lang.pick("Обновить", "Update")).size(13),
            true,
            [6, 12],
        )
        .on_press(Message::AboutAction(AboutMessage::DoSelfUpdate))
    } else {
        button("").height(0).width(0).style(style::Button::Hidden)
    };

    let apps_btn = nav_button(
        text(lang.pick("Приложения", "Apps")).size(13),
        active_view == View::List,
        [6, 12],
    )
    .on_press(Message::AppsPress);
    let apps_btn = tooltip(
        apps_btn,
        lang.pick(
            "Список приложений (Ctrl+Shift+A)",
            "Apps list (Ctrl+Shift+A)",
        ),
        tooltip::Position::Bottom,
    )
    .style(style::Container::Tooltip)
    .gap(4);

    let about_btn = nav_button(
        text(lang.pick("О программе", "About")).size(13),
        active_view == View::About,
        [6, 12],
    )
    .on_press(Message::AboutPressed);
    let about_btn = tooltip(
        about_btn,
        lang.pick("О программе (Ctrl+Shift+I)", "About (Ctrl+Shift+I)"),
        tooltip::Position::Bottom,
    )
    .style(style::Container::Tooltip)
    .gap(4);

    let guide_btn = nav_button(text(lang.pick("Гайд", "Guide")).size(13), false, [6, 12])
        .on_press(Message::OpenOnboarding);
    let guide_btn = tooltip(
        guide_btn,
        lang.pick("Обучение и подключение", "Setup & usage guide"),
        tooltip::Position::Bottom,
    )
    .style(style::Container::Tooltip)
    .gap(4);

    let settings_btn = nav_button(
        text("\u{E994}")
            .font(ICONS)
            .size(13)
            .width(18)
            .align_x(alignment::Horizontal::Center),
        active_view == View::Settings,
        [7, 10],
    )
    .on_press(Message::SettingsPressed);

    let settings_btn = tooltip(
        settings_btn,
        lang.pick("Настройки (Ctrl+Shift+S)", "Settings (Ctrl+Shift+S)"),
        tooltip::Position::Bottom,
    )
    .style(style::Container::Tooltip)
    .gap(4);

    let mode_switch = container(
        row![
            button(
                text(lang.pick("Обычный", "Simple"))
                    .size(12)
                    .align_x(alignment::Horizontal::Center),
            )
            .padding([4, 9])
            .style(style::Button::Pill(app_mode == AppMode::Simple))
            .on_press(Message::SetAppMode(AppMode::Simple)),
            button(text("PRO").size(12).align_x(alignment::Horizontal::Center),)
                .padding([4, 9])
                .style(style::Button::Pill(app_mode == AppMode::Pro))
                .on_press(Message::SetAppMode(AppMode::Pro)),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(style::Container::Background);

    let lang_switch = container(
        row![
            button(text("RU").size(12).align_x(alignment::Horizontal::Center))
                .padding([4, 8])
                .style(style::Button::Pill(lang == Lang::Ru))
                .on_press(Message::SetLang(Lang::Ru)),
            button(text("EN").size(12).align_x(alignment::Horizontal::Center))
                .padding([4, 8])
                .style(style::Button::Pill(lang == Lang::En))
                .on_press(Message::SetLang(Lang::En)),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(style::Container::Background);

    let device_list_text = match apps_view.loading_state {
        ListLoadingState::FindingPhones => text(lang.pick(
            "Поиск подключённых устройств...",
            "Finding connected devices...",
        )),
        _ => text(lang.pick("Устройства не найдены", "No devices found")),
    };

    let row = match selected_device {
        Some(phone) => {
            let battery_badge: Element<'a, Message, Theme, Renderer> =
                if let Some(level) = phone.battery_level {
                    let color = if level < 20 {
                        Color::from_rgb8(0xFB, 0xBF, 0x24)
                    } else {
                        Color::from_rgb8(0x34, 0xD3, 0x99)
                    };
                    container(text(format!("🔋 {level}%")).size(13))
                        .padding([4, 8])
                        .style(style::Container::Badge(color, 0.14))
                        .into()
                } else {
                    Space::new().width(0).into()
                };

            row![
                reboot_btn,
                apps_refresh_tooltip,
                pick_list(device_list, Some(phone), Message::DeviceSelected),
                battery_badge,
                Space::new().width(Length::Fill).height(Length::Shrink),
                uad_version_text,
                update_btn,
                apps_btn,
                about_btn,
                guide_btn,
                settings_btn,
                mode_switch,
                lang_switch,
            ]
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .spacing(8)
        }
        None => row![
            reboot_btn,
            apps_refresh_tooltip,
            device_list_text,
            Space::new().width(Length::Fill).height(Length::Shrink),
            uad_version_text,
            update_btn,
            apps_btn,
            about_btn,
            guide_btn,
            settings_btn,
            mode_switch,
            lang_switch,
        ]
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .spacing(8),
    };

    container(row)
        .width(Length::Fill)
        .padding(10)
        .style(style::Container::Frame)
        .into()
}
