use crate::i18n::{Lang, detect_vendor, parse_package_description, removal_label, state_label};
use crate::style;
use crate::theme::Theme;
use crate::views::settings::Settings;
use crate::widgets::text;
use iced::widget::{Space, button, checkbox, column, container, row};
use iced::{Alignment, Color, Element, Length, Renderer, Task, alignment};
use log::warn;
use uad_core::sync::{CorePackage, Phone};
use uad_core::uad_lists::{PackageState, Removal, UadList};

#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "UI row tracks independent selection, expansion, and deletion flags"
)]
pub struct PackageRow {
    pub name: String,
    pub description: String,
    pub description_en: String,
    pub dependencies: Vec<String>,
    pub needed_by: Vec<String>,
    pub removal: Removal,
    pub state: PackageState,
    pub list: UadList,
    pub selected: bool,
    pub current: bool,
    pub is_deletable: bool,
    pub permanently_deleted: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    PackagePressed,
    ActionPressed,
    DeletePermanently,
    ToggleSelection(bool),
}

impl PackageRow {
    #[must_use]
    pub fn new(
        name: &str,
        description: &str,
        removal: Removal,
        state: PackageState,
        list: UadList,
        selected: bool,
        current: bool,
    ) -> Self {
        Self {
            name: name.to_string(),
            description: description.to_string(),
            description_en: String::new(),
            dependencies: Vec::new(),
            needed_by: Vec::new(),
            removal,
            state,
            list,
            selected,
            current,
            is_deletable: false,
            permanently_deleted: false,
        }
    }

    #[must_use]
    pub fn active_description(&self, lang: Lang) -> &str {
        match lang {
            Lang::Ru => &self.description,
            Lang::En => {
                if self.description_en.is_empty() {
                    &self.description
                } else {
                    &self.description_en
                }
            }
        }
    }

    #[allow(
        clippy::unused_self,
        reason = "Consistent component API; may change later"
    )]
    pub fn update(&mut self, _message: &Message) -> Task<Message> {
        Task::none()
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Rich card layout with badges, preview, and action button"
    )]
    pub fn view(
        &self,
        settings: &Settings,
        _phone: &Phone,
        permanent_delete_mode: bool,
    ) -> Element<'_, Message, Theme, Renderer> {
        let lang = settings.lang;
        let button_style: fn(&Theme, iced::widget::button::Status) -> iced::widget::button::Style;
        let action_text;
        let action_btn;
        let selection_checkbox;

        if permanent_delete_mode && self.is_deletable && !self.permanently_deleted {
            action_text = lang.pick("Удалить навсегда", "Delete forever");
            button_style = style::Button::UninstallPackage;
            selection_checkbox = checkbox(self.selected)
                .on_toggle(Message::ToggleSelection)
                .size(20)
                .style(style::CheckBox::PackageEnabled);
            action_btn = button(
                text(action_text)
                    .align_x(alignment::Horizontal::Center)
                    .width(135),
            )
            .on_press(Message::DeletePermanently);
        } else {
            match self.state {
                PackageState::Enabled => {
                    action_text = if settings.device.disable_mode {
                        lang.pick("Отключить", "Disable")
                    } else {
                        lang.pick("Удалить", "Uninstall")
                    };
                    button_style = style::Button::UninstallPackage;
                }
                PackageState::Disabled => {
                    action_text = lang.pick("Включить", "Enable");
                    button_style = style::Button::RestorePackage;
                }
                PackageState::Uninstalled => {
                    action_text = lang.pick("Восстановить", "Restore");
                    button_style = style::Button::RestorePackage;
                }
                PackageState::All => {
                    action_text = lang.pick("Ошибка", "Error");
                    button_style = style::Button::RestorePackage;
                    warn!("Incredible! Something impossible happened!");
                }
            }

            if self.removal != Removal::Unsafe
                || self.state != PackageState::Enabled
                || settings.general.expert_mode
            {
                selection_checkbox = checkbox(self.selected)
                    .on_toggle(Message::ToggleSelection)
                    .size(20)
                    .style(style::CheckBox::PackageEnabled);

                action_btn = button(
                    text(action_text)
                        .align_x(alignment::Horizontal::Center)
                        .width(135),
                )
                .on_press(Message::ActionPressed);
            } else {
                selection_checkbox = checkbox(self.selected)
                    .on_toggle(Message::ToggleSelection)
                    .size(20)
                    .style(style::CheckBox::PackageDisabled);

                action_btn = button(
                    text(action_text)
                        .align_x(alignment::Horizontal::Center)
                        .width(135),
                );
            }
        }

        let active_desc = self.active_description(lang);
        let parsed = parse_package_description(&self.name, active_desc, self.removal, lang);
        let vendor = detect_vendor(&self.name, self.list, lang);

        let risk_color = match self.removal {
            Removal::Recommended => Color::from_rgb8(0x34, 0xD3, 0x99),
            Removal::Advanced => Color::from_rgb8(0xFB, 0xBF, 0x24),
            Removal::Expert => Color::from_rgb8(0xFB, 0x92, 0x3C),
            Removal::Unsafe => Color::from_rgb8(0xF8, 0x71, 0x71),
            Removal::Unlisted | Removal::All => Color::from_rgb8(0x38, 0xBD, 0xF8),
        };
        let risk_badge = container(text(removal_label(self.removal, lang)).size(12))
            .padding([2, 8])
            .style(style::Container::Badge(risk_color, 0.14));

        let status_color = match self.state {
            PackageState::Disabled | PackageState::Uninstalled => {
                Color::from_rgb8(0x81, 0x8C, 0xF8)
            }
            PackageState::Enabled | PackageState::All => Color::from_rgb8(0x94, 0xA3, 0xB8),
        };
        let status_badge = container(text(state_label(self.state, lang)).size(12))
            .padding([2, 8])
            .style(style::Container::Badge(status_color, 0.15));

        let vendor_badge =
            container(text(vendor).size(12))
                .padding([2, 8])
                .style(style::Container::Badge(
                    Color::from_rgb8(0x64, 0x74, 0x8B),
                    0.15,
                ));

        let header_row = row![
            text(parsed.title).size(15),
            risk_badge,
            status_badge,
            vendor_badge,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let pkg_id_text = text(&self.name)
            .size(12)
            .style(style::Text::Color(Color::from_rgb8(0x81, 0x8C, 0xF8)));

        let body_str = if self.current {
            parsed.full_body
        } else {
            parsed.preview
        };
        let preview_text = text(body_str).size(13).style(style::Text::Commentary);

        let mut card_body = column![header_row, pkg_id_text, preview_text].spacing(4);

        if self.current {
            if !self.dependencies.is_empty() {
                card_body = card_body.push(
                    text(format!(
                        "{}{}",
                        lang.pick("Зависит от: ", "Depends on: "),
                        self.dependencies.join(", ")
                    ))
                    .size(12)
                    .style(style::Text::Commentary),
                );
            }
            if !self.needed_by.is_empty() {
                card_body = card_body.push(
                    text(format!(
                        "{}{}",
                        lang.pick("Нужен для: ", "Needed by: "),
                        self.needed_by.join(", ")
                    ))
                    .size(12)
                    .style(style::Text::Commentary),
                );
            }
        }

        if let Some(impact) = parsed.impact {
            let impact_box = container(text(format!("💡 {impact}")).size(12))
                .padding([4, 8])
                .width(Length::Fill)
                .style(style::Container::ImpactBox);
            card_body = card_body.push(impact_box);
        }

        row![
            button(
                row![
                    selection_checkbox,
                    card_body.width(Length::Fill),
                    action_btn.style(button_style)
                ]
                .spacing(12)
                .align_y(Alignment::Center)
            )
            .padding(12)
            .style(if self.current {
                style::Button::SelectedPackage
            } else {
                style::Button::NormalPackage
            })
            .width(Length::Fill)
            .on_press(Message::PackagePressed),
            Space::new().width(Length::Fixed(12.0))
        ]
        .align_y(Alignment::Center)
        .into()
    }
}

// Conversions between PackageRow and CorePackage
impl From<CorePackage> for PackageRow {
    fn from(core: CorePackage) -> Self {
        Self {
            name: core.name,
            description: core.description,
            description_en: String::new(),
            dependencies: Vec::new(),
            needed_by: Vec::new(),
            removal: core.removal,
            state: core.state,
            list: core.list,
            selected: false,
            current: false,
            is_deletable: false,
            permanently_deleted: false,
        }
    }
}

impl From<&CorePackage> for PackageRow {
    fn from(core: &CorePackage) -> Self {
        Self {
            name: core.name.clone(),
            description: core.description.clone(),
            description_en: String::new(),
            dependencies: Vec::new(),
            needed_by: Vec::new(),
            removal: core.removal,
            state: core.state,
            list: core.list,
            selected: false,
            current: false,
            is_deletable: false,
            permanently_deleted: false,
        }
    }
}

impl From<&PackageRow> for CorePackage {
    fn from(row: &PackageRow) -> Self {
        Self {
            name: row.name.clone(),
            description: row.description.clone(),
            removal: row.removal,
            state: row.state,
            list: row.list,
        }
    }
}

impl From<PackageRow> for CorePackage {
    fn from(row: PackageRow) -> Self {
        Self {
            name: row.name,
            description: row.description,
            removal: row.removal,
            state: row.state,
            list: row.list,
        }
    }
}
