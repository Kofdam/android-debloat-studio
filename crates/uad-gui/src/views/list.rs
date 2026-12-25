use crate::helpers::button_primary;
use crate::i18n::{Lang, list_label, removal_label};
use crate::style;
use crate::theme::Theme;
use crate::widgets::navigation_menu::ICONS;
use log::{error, info, warn};
use std::collections::BTreeSet;
use std::path::PathBuf;
use uad_core::config::DeviceSettings;
use uad_core::sync::{
    AdbError, Phone, User, apply_pkg_state_commands, permanent_uninstall_package,
};
use uad_core::uad_lists::{
    Opposite, PackageHashMap, PackageState, Removal, UadList, UadListState, load_debloat_lists,
    load_en_debloat_lists,
};
use uad_core::utils::{
    EXPORT_FILE_NAME, NAME, export_selection, fetch_packages_with_deletable, matches_search,
    open_url,
};

use crate::views::settings::Settings;
use crate::widgets::modal::Modal;
use crate::widgets::package_row::{Message as RowMessage, PackageRow};
use crate::widgets::text;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{
    Column, Space, button, checkbox, column, container, pick_list, radio, row, rule, scrollable,
    text_input, tooltip,
};
use iced::{Alignment, Color, Element, Length, Renderer, Task, alignment};

#[derive(Debug, Default, Clone)]
pub struct PackageInfo {
    pub i_user: usize,
    pub index: usize,
    pub removal: String,
    pub before_cross_user_states: Vec<(u16, PackageState)>,
}

#[derive(Default, Debug, Clone)]
pub enum LoadingState {
    DownloadingList,
    #[default]
    FindingPhones,
    LoadingPackages,
    UpdatingUad,
    Ready,
    RestoringDevice(String),
    FailedToUpdate,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuickFilter {
    All,
    #[default]
    Safe,
    Caution,
    Disabled,
    Oem,
    Google,
    Deletable,
    Danger,
    Unlisted,
}

#[derive(Debug)]
#[allow(clippy::struct_excessive_bools, reason = "UI flags and modal toggles")]
pub struct List {
    pub loading_state: LoadingState,
    pub uad_lists: PackageHashMap,
    /// packages of all users of the phone
    pub phone_packages: Vec<Vec<PackageRow>>,
    /// `phone_packages` indexes of the selected user (= what you see on screen)
    filtered_packages: Vec<usize>,
    /// Vec of `(user_index, pkg_index)`
    selected_packages: Vec<(usize, usize)>,
    active_filters: BTreeSet<QuickFilter>,
    hide_disabled: bool,
    pub selected_user: Option<User>,
    pub input_value: String,
    selection_modal: bool,
    confirm_delete_modal: Option<(usize, usize)>,
    error_modal: Option<String>,
    export_modal: bool,
    current_package_index: usize,
    adb_status: Option<bool>,
    copy_confirmation: bool,
    fallback_notifications: Vec<String>,
}

impl Default for List {
    fn default() -> Self {
        Self {
            loading_state: LoadingState::default(),
            uad_lists: PackageHashMap::default(),
            phone_packages: Vec::new(),
            filtered_packages: Vec::new(),
            selected_packages: Vec::new(),
            active_filters: BTreeSet::from([QuickFilter::Safe]),
            hide_disabled: true,
            selected_user: None,
            input_value: String::new(),
            selection_modal: false,
            confirm_delete_modal: None,
            error_modal: None,
            export_modal: false,
            current_package_index: 0,
            adb_status: None,
            copy_confirmation: false,
            fallback_notifications: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    LoadUadList(bool),
    LoadPhonePackages((PackageHashMap, UadListState)),
    RestoringDevice(Result<PackageInfo, AdbError>),
    ApplyFilters(Vec<Vec<PackageRow>>),
    DismissFallbackNotifications,
    VerifyAndFallbackFinished(VerifyAndFallbackResult),
    SearchInputChanged(String),
    ToggleSelectAllInFilter,
    QuickFilterSelected(QuickFilter),
    ToggleHideDisabled(bool),
    UserSelected(User),
    ApplyActionOnSelection,
    List(usize, RowMessage),
    VerifyAndFallback(Result<PackageInfo, AdbError>),
    Nothing,
    ModalHide,
    ModalUserSelected(User),
    ModalValidate,
    ConfirmPermanentDelete,
    PermanentDeleteFinished {
        i_user: usize,
        i_package: usize,
        result: Result<String, AdbError>,
    },
    ClearSelectedPackages,
    ADBSatisfied(bool),
    RetryAdbCheck,
    OpenOnboarding,
    UpdateFailed,
    GoToUrl(PathBuf),
    ExportSelection,
    SelectionExported(Result<bool, String>),
    CopyError(String),
    HideCopyConfirmation,
}

pub struct SummaryEntry {
    category: Removal,
    discard: u8,
    restore: u8,
}

#[derive(Debug, Clone)]
pub struct VerifyAndFallbackResult {
    pub i_user: usize,
    pub index: usize,
    pub new_state: PackageState,
    pub notification: Option<String>,
    pub error_modal: Option<String>,
}

impl From<Removal> for SummaryEntry {
    fn from(category: Removal) -> Self {
        Self {
            category,
            discard: 0,
            restore: 0,
        }
    }
}

impl List {
    pub fn update(
        &mut self,
        settings: &mut Settings,
        selected_device: &mut Phone,
        list_update_state: &mut UadListState,
        message: Message,
    ) -> Task<Message> {
        match message {
            Message::ModalHide => self.on_modal_hide(),
            Message::ModalValidate => self.on_modal_validate(settings, selected_device),
            Message::ConfirmPermanentDelete => self.on_confirm_permanent_delete(selected_device),
            Message::PermanentDeleteFinished {
                i_user,
                i_package,
                result,
            } => self.on_permanent_delete_finished(i_user, i_package, result),
            Message::RestoringDevice(output) => self.on_restoring_device(output),
            Message::LoadUadList(remote) => self.on_load_uad_list(remote, selected_device),
            Message::LoadPhonePackages(payload) => {
                self.on_load_phone_packages(payload, selected_device, list_update_state)
            }
            Message::ApplyFilters(packages) => self.on_apply_filters(packages),
            Message::DismissFallbackNotifications => self.on_dismiss_fallback_notifications(),
            Message::ToggleSelectAllInFilter => {
                self.on_toggle_select_all_in_filter(settings, selected_device)
            }
            Message::SearchInputChanged(letter) => self.on_search_input_changed(letter),
            Message::QuickFilterSelected(filter) => self.on_quick_filter_selected(filter),
            Message::ToggleHideDisabled(hide) => self.on_toggle_hide_disabled(hide),
            Message::List(i, row_msg) => self.on_list_row(i, &row_msg, settings, selected_device),
            Message::ApplyActionOnSelection => self.on_apply_action_on_selection(),
            Message::UserSelected(user) => self.on_user_selected(user),
            Message::VerifyAndFallback(res) => {
                self.on_verify_and_fallback(res, settings, selected_device)
            }
            Message::VerifyAndFallbackFinished(result) => {
                self.on_verify_and_fallback_finished(result)
            }
            Message::ModalUserSelected(user) => {
                self.on_modal_user_selected(user, settings, selected_device, list_update_state)
            }
            Message::ClearSelectedPackages => self.on_clear_selected_packages(),
            Message::ADBSatisfied(result) => self.on_adb_satisfied(result),
            Message::RetryAdbCheck => {
                self.adb_status = None;
                self.loading_state = LoadingState::FindingPhones;
                Task::none()
            }
            Message::OpenOnboarding | Message::Nothing => Task::none(),
            Message::UpdateFailed => self.on_update_failed(),
            Message::GoToUrl(url) => Self::on_go_to_url(url),
            Message::ExportSelection => self.on_export_selection(),
            Message::SelectionExported(res) => self.on_selection_exported(res),
            Message::CopyError(err) => self.on_copy_error(err),
            Message::HideCopyConfirmation => self.on_hide_copy_confirmation(),
        }
    }

    pub fn refresh_after_external_change(&mut self) {
        Self::filter_package_lists(self);
    }

    #[must_use]
    pub fn is_device_ready(&self, selected_device: &Phone) -> bool {
        self.adb_status != Some(false)
            && matches!(self.loading_state, LoadingState::Ready)
            && !selected_device.adb_id.is_empty()
    }

    // Handle verification completion on the UI thread after async work
    fn on_verify_and_fallback_finished(
        &mut self,
        result: VerifyAndFallbackResult,
    ) -> Task<Message> {
        let package = &mut self.phone_packages[result.i_user][result.index];
        if let Some(notification) = result.notification {
            self.fallback_notifications.push(notification);
        }
        if let Some(err) = result.error_modal {
            self.error_modal = Some(err);
        }
        package.state = result.new_state;
        package.selected = false;
        self.selected_packages
            .retain(|&x| x.1 != result.index && x.0 != result.i_user);
        Self::filter_package_lists(self);
        Task::none()
    }

    /// Builds the main view for the app list interface
    pub fn view(
        &self,
        settings: &Settings,
        selected_device: &Phone,
    ) -> Element<'_, Message, Theme, Renderer> {
        let lang = settings.lang;

        if self.adb_status == Some(false) {
            return adb_missing_view(lang);
        }

        match &self.loading_state {
            LoadingState::DownloadingList => waiting_view(
                &match lang {
                    Lang::Ru => format!("Загрузка актуальной базы {NAME}... Подождите..."),
                    Lang::En => format!("Loading {NAME} package database... Please wait..."),
                },
                Some(
                    button(lang.pick("Загрузить оффлайн", "Load offline"))
                        .on_press(Message::LoadUadList(false)),
                ),
                style::Text::Default,
            ),
            LoadingState::FindingPhones => waiting_view(
                lang.pick(
                    "Проверка ADB и поиск подключённых устройств...",
                    "Checking ADB and searching for connected devices...",
                ),
                None,
                style::Text::Default,
            ),
            LoadingState::LoadingPackages => waiting_view(
                lang.pick(
                    "Считывание списка пакетов с устройства. Подождите...",
                    "Loading packages from device. Please wait...",
                ),
                None,
                style::Text::Default,
            ),
            LoadingState::UpdatingUad => waiting_view(
                &match lang {
                    Lang::Ru => format!("Обновление {NAME}. Подождите..."),
                    Lang::En => format!("Updating {NAME}. Please wait..."),
                },
                None,
                style::Text::Default,
            ),
            LoadingState::RestoringDevice(device) => waiting_view(
                &match lang {
                    Lang::Ru => format!("Восстановление устройства: {device}"),
                    Lang::En => format!("Restoring device: {device}"),
                },
                None,
                style::Text::Default,
            ),
            LoadingState::Ready => {
                if selected_device.adb_id.is_empty() {
                    no_device_view(lang)
                } else {
                    self.ready_view(settings, selected_device)
                }
            }
            LoadingState::FailedToUpdate => waiting_view(
                lang.pick("Не удалось скачать обновление", "Failed to download update"),
                Some(button(lang.pick("Назад", "Back")).on_press(Message::LoadUadList(false))),
                style::Text::Danger,
            ),
        }
    }

    fn stats_cards_row(&self, lang: Lang) -> Element<'_, Message, Theme, Renderer> {
        let user_pkgs = self
            .phone_packages
            .get(self.selected_user.unwrap_or_default().index)
            .map_or(&[][..], Vec::as_slice);

        let safe_count = user_pkgs
            .iter()
            .filter(|p| p.removal == Removal::Recommended && p.state == PackageState::Enabled)
            .count();
        let caution_count = user_pkgs
            .iter()
            .filter(|p| {
                matches!(p.removal, Removal::Advanced | Removal::Expert)
                    && p.state == PackageState::Enabled
            })
            .count();
        let disabled_count = user_pkgs
            .iter()
            .filter(|p| matches!(p.state, PackageState::Disabled | PackageState::Uninstalled))
            .count();
        let danger_count = user_pkgs
            .iter()
            .filter(|p| p.removal == Removal::Unsafe)
            .count();

        let make_card = |label: &'static str, count: usize, accent: Color, filter: QuickFilter| {
            let active = self.active_filters.contains(&filter);
            button(
                column![
                    text(label).size(12).style(style::Text::Commentary),
                    text(count.to_string())
                        .size(22)
                        .style(style::Text::Color(accent)),
                ]
                .spacing(2),
            )
            .padding([10, 14])
            .width(Length::FillPortion(1))
            .style(style::Button::StatCard(accent, active))
            .on_press(Message::QuickFilterSelected(filter))
        };

        row![
            make_card(
                lang.pick("Безопасно отключить", "Safe to disable"),
                safe_count,
                Color::from_rgb8(0x10, 0xB9, 0x81),
                QuickFilter::Safe,
            ),
            make_card(
                lang.pick("С осторожностью", "Caution"),
                caution_count,
                Color::from_rgb8(0xF5, 0x9E, 0x0B),
                QuickFilter::Caution,
            ),
            make_card(
                lang.pick("Отключено сейчас", "Disabled now"),
                disabled_count,
                Color::from_rgb8(0x81, 0x8C, 0xF8),
                QuickFilter::Disabled,
            ),
            make_card(
                lang.pick("Системные / Опасно", "System / Unsafe"),
                danger_count,
                Color::from_rgb8(0xF4, 0x3F, 0x5E),
                QuickFilter::Danger,
            ),
        ]
        .spacing(10)
        .width(Length::Fill)
        .into()
    }

    fn filter_pills_row(
        &self,
        selected_device: &Phone,
        lang: Lang,
    ) -> Element<'_, Message, Theme, Renderer> {
        let user_pkgs = self
            .phone_packages
            .get(self.selected_user.unwrap_or_default().index)
            .map_or(&[][..], Vec::as_slice);
        let oem_label = detect_device_oem_label(&selected_device.model, user_pkgs, lang);

        let make_pill = |label: &'static str, filter: QuickFilter| {
            let active = if filter == QuickFilter::All {
                self.active_filters.is_empty()
            } else {
                self.active_filters.contains(&filter)
            };
            button(text(label).size(13))
                .padding([5, 11])
                .style(style::Button::Pill(active))
                .on_press(Message::QuickFilterSelected(filter))
        };

        let hide_disabled_cb = checkbox(self.hide_disabled)
            .label(lang.pick(
                "Не отображать отключённые сервисы",
                "Hide disabled services",
            ))
            .on_toggle(Message::ToggleHideDisabled)
            .size(18)
            .style(style::CheckBox::SettingsEnabled);

        row![
            make_pill(lang.pick("Все", "All"), QuickFilter::All),
            make_pill(lang.pick("Безопасно", "Safe"), QuickFilter::Safe),
            make_pill(lang.pick("Осторожно", "Caution"), QuickFilter::Caution),
            make_pill(lang.pick("Отключённые", "Disabled"), QuickFilter::Disabled),
            make_pill(oem_label, QuickFilter::Oem),
            make_pill("Google", QuickFilter::Google),
            make_pill(
                lang.pick("Удалить навсегда", "Deletable"),
                QuickFilter::Deletable,
            ),
            make_pill(lang.pick("Опасно", "Unsafe"), QuickFilter::Danger),
            make_pill(
                lang.pick("Не протестировано", "Untested"),
                QuickFilter::Unlisted,
            ),
            Space::new().width(Length::Fill),
            hide_disabled_cb,
        ]
        .spacing(8)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .into()
    }

    fn control_panel(
        &self,
        settings: &Settings,
        selected_device: &Phone,
    ) -> Element<'_, Message, Theme, Renderer> {
        let lang = settings.lang;
        let search_packages = text_input(
            lang.pick(
                "Поиск по названию, package ID и описанию...",
                "Search by name, package ID, or description...",
            ),
            &self.input_value,
        )
        .width(Length::Fill)
        .on_input(Message::SearchInputChanged)
        .padding([6, 12]);

        let mut toolbar = row![search_packages];

        if selected_device.user_list.len() > 1 {
            let user_picklist = pick_list(
                selected_device.user_list.clone(),
                self.selected_user,
                Message::UserSelected,
            )
            .width(105);
            toolbar = toolbar.push(user_picklist);
        }

        let toolbar_row = toolbar
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .spacing(8);

        column![
            self.stats_cards_row(lang),
            toolbar_row,
            self.filter_pills_row(selected_device, lang),
            self.selection_actions_row(settings, lang),
        ]
        .spacing(10)
        .width(Length::Fill)
        .into()
    }

    fn selectable_filter_indices(&self, settings: &Settings, user_index: usize) -> Vec<usize> {
        self.filtered_packages
            .iter()
            .copied()
            .filter(|&i| {
                self.phone_packages
                    .get(user_index)
                    .and_then(|pkgs| pkgs.get(i))
                    .is_some_and(|p| {
                        p.removal != Removal::Unsafe
                            || p.state != PackageState::Enabled
                            || settings.general.expert_mode
                    })
            })
            .collect()
    }

    fn selection_actions_row(
        &self,
        settings: &Settings,
        lang: Lang,
    ) -> Element<'_, Message, Theme, Renderer> {
        let user_index = self.selected_user.unwrap_or_default().index;
        let selectable_indices = self.selectable_filter_indices(settings, user_index);
        let selectable_count = selectable_indices.len();
        let selected_in_filter = selectable_indices
            .iter()
            .filter(|&&i| {
                self.phone_packages
                    .get(user_index)
                    .and_then(|pkgs| pkgs.get(i))
                    .is_some_and(|p| p.selected)
            })
            .count();
        let all_filter_selected = selectable_count > 0 && selected_in_filter == selectable_count;

        let select_all_label = if all_filter_selected {
            format!("{}: {selected_in_filter}", lang.pick("Выбрано", "Selected"))
        } else {
            lang.pick("Выбрать всё", "Select all").to_string()
        };

        let mut select_all_btn = button(text(select_all_label).size(13))
            .padding([6, 12])
            .style(style::Button::Pill(all_filter_selected));
        if selectable_count > 0 {
            select_all_btn = select_all_btn.on_press(Message::ToggleSelectAllInFilter);
        }

        let mut clear_sel_btn = button(text(lang.pick("Снять выбор", "Clear selection")).size(13))
            .padding([6, 12])
            .style(style::Button::Pill(false));
        if !self.selected_packages.is_empty() {
            clear_sel_btn = clear_sel_btn.on_press(Message::ClearSelectedPackages);
        }

        let shown_text = text(format!(
            "{}: {}",
            lang.pick("Показано", "Shown"),
            self.filtered_packages.len()
        ))
        .size(12)
        .style(style::Text::Commentary);

        row![
            select_all_btn,
            clear_sel_btn,
            Space::new().width(6),
            shown_text,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Complex layout; further refactor later"
    )]
    fn ready_view(
        &self,
        settings: &Settings,
        selected_device: &Phone,
    ) -> Element<'_, Message, Theme, Renderer> {
        let lang = settings.lang;
        let user_index = self.selected_user.unwrap_or_default().index;
        let packages_col: Element<'_, Message, Theme, Renderer> = if self
            .filtered_packages
            .is_empty()
        {
            container(
                    text(lang.pick(
                        "По текущим фильтрам ничего не найдено. Попробуйте сменить вкладку или снять галочку «Не отображать отключённые сервисы».",
                        "No matching packages found. Try another filter or uncheck 'Hide disabled services'.",
                    ))
                    .style(style::Text::Commentary),
                )
                .padding(24)
                .width(Length::Fill)
                .center_x(Length::Fill)
                .into()
        } else {
            let permanent_delete_mode = self.active_filters.contains(&QuickFilter::Deletable);
            self.filtered_packages
                .iter()
                .fold(column![].spacing(8), |col, &i| {
                    col.push(
                        self.phone_packages[user_index][i]
                            .view(settings, selected_device, permanent_delete_mode)
                            .map(move |msg| Message::List(i, msg)),
                    )
                })
                .into()
        };

        let packages_scrollable = scrollable(packages_col)
            .height(Length::Fill)
            .style(style::Scrollable::Packages);

        let review_selection = {
            let tmp_widget = text(format!(
                "{} ({})",
                lang.pick("Просмотреть выбранное", "Review selection"),
                self.selected_packages.len()
            ));
            if self.selected_packages.is_empty() {
                button(tmp_widget).padding([6, 12])
            } else {
                button_primary(tmp_widget)
                    .padding([6, 12])
                    .on_press(Message::ApplyActionOnSelection)
            }
        };

        let mut export_selection = button(text(format!(
            "{} ({})",
            lang.pick("Экспорт выбора", "Export selection"),
            self.selected_packages.len()
        )))
        .padding([6, 12]);
        if !self.selected_packages.is_empty() {
            export_selection = export_selection
                .on_press(Message::ExportSelection)
                .style(style::Button::Primary);
        }
        // lock
        let export_selection = export_selection;

        let action_row = row![
            export_selection,
            Space::new().width(Length::Fill).height(Length::Shrink),
            review_selection
        ]
        .width(Length::Fill)
        .spacing(10)
        .align_y(Alignment::Center);

        let unavailable = container(
                    column![
                        text(lang.pick(
                            "ADB не имеет доступа к этому профилю!",
                            "ADB doesn't have access to this user profile!",
                        ))
                        .size(20)
                        .style(style::Text::Danger),
                        text(lang.pick(
                            "Скорее всего, это рабочий профиль (или «Защищённая папка» на устройствах Samsung). Единственный способ — полностью отключить рабочий профиль в настройках устройства.",
                            "This is likely a work profile (or Samsung Secure Folder). The only way to access it is to remove the work profile in device settings.",
                        ))
                        .style(style::Text::Commentary)
                        .align_x(alignment::Horizontal::Center),
                    ]
                    .spacing(6)
                    .align_x(Alignment::Center)
                )
                .padding(10)
                .center_x(Length::Shrink)
                .style(style::Container::BorderedFrame);

        let control_panel = self.control_panel(settings, selected_device);

        let battery_banner: Element<'_, Message, Theme, Renderer> = if let Some(level) =
            selected_device.battery_level.filter(|&b| b < 20)
        {
            container(
                    text(match lang {
                        Lang::Ru => format!(
                            "⚠️ Низкий заряд батареи: {level}%. Перед массовым отключением служб подключите зарядку."
                        ),
                        Lang::En => format!(
                            "⚠️ Low device battery: {level}%. Please charge your phone before disabling many services."
                        ),
                    })
                    .size(13),
                )
                .padding([8, 12])
                .width(Length::Fill)
                .style(style::Container::WarningBanner)
                .into()
        } else {
            Space::new().into()
        };

        // Fallback notifications area
        let notifications_area: Element<'_, Message, Theme, Renderer> =
            if self.fallback_notifications.is_empty() {
                Space::new().into()
            } else {
                let notification_texts: Vec<_> = self
                    .fallback_notifications
                    .iter()
                    .map(|msg| text(msg).style(style::Text::Commentary).into())
                    .collect();

                container(
                    column![
                        text(lang.pick(
                            "Выполнены запасные действия:",
                            "Fallback actions performed:",
                        ))
                        .style(style::Text::Default),
                        column(notification_texts).spacing(4),
                        row![
                            Space::new().width(Length::Fill).height(Length::Shrink),
                            button(text(lang.pick("Скрыть", "Dismiss")))
                                .on_press(Message::DismissFallbackNotifications)
                                .style(style::Button::Primary)
                                .padding([4, 10]),
                        ]
                    ]
                    .spacing(6),
                )
                .padding(8)
                .style(style::Container::BorderedFrame)
                .into()
            };

        let permanent_delete_banner: Element<'_, Message, Theme, Renderer> = if self
            .active_filters
            .contains(&QuickFilter::Deletable)
        {
            container(
                    text(lang.pick(
                        "⚠️ Показаны предустановленные OEM- и Google-приложения, которые можно удалить с телефона навсегда (pm uninstall). Восстановить их из бэкапа не получится.",
                        "⚠️ Showing OEM & Google preload apps that can be permanently uninstalled (pm uninstall). They cannot be restored from backups.",
                    ))
                    .size(13),
                )
                .padding([8, 12])
                .width(Length::Fill)
                .style(style::Container::WarningBanner)
                .into()
        } else {
            Space::new().into()
        };

        let content = if selected_device.user_list.is_empty()
            || match self.selected_user {
                Some(u) => !self.phone_packages[u.index].is_empty(),
                // If no user has been selected,
                // then it could be considered as "equivalent"
                // to the case where the `user_list` is empty?
                // However, this is inconsistent,
                // because other parts of the code simply use a `default` `User`.
                None => true,
            } {
            column![
                battery_banner,
                control_panel,
                permanent_delete_banner,
                notifications_area,
                packages_scrollable,
                action_row,
            ]
        } else {
            column![
                battery_banner,
                control_panel,
                permanent_delete_banner,
                notifications_area,
                container(unavailable)
                    .height(Length::Fill)
                    .center_y(Length::Fill),
            ]
        }
        .width(Length::Fill)
        .spacing(10)
        .align_x(Alignment::Center);

        if let Some((u_idx, p_idx)) = self.confirm_delete_modal
            && let Some(pkg) = self
                .phone_packages
                .get(u_idx)
                .and_then(|pkgs| pkgs.get(p_idx))
        {
            return confirm_permanent_delete_modal(pkg, content.padding(10), lang).into();
        }

        if self.selection_modal {
            return Modal::new(
                content.padding(10),
                self.apply_selection_modal(
                    selected_device,
                    settings,
                    &self.phone_packages[self.selected_user.unwrap_or_default().index],
                ),
            )
            .on_blur(Message::ModalHide)
            .into();
        }

        if self.export_modal {
            let title = container(
                row![text(lang.pick("Готово", "Success")).size(24)].align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .style(style::Container::Frame)
            .padding([10, 0])
            .center_y(Length::Shrink)
            .center_x(Length::Shrink);

            let text_box = row![
                text(match lang {
                    Lang::Ru => format!(
                        "Выбранные пакеты сохранены в файл.\nФайл создан в той же папке, где находится {NAME}."
                    ),
                    Lang::En => format!(
                        "Selected packages exported.\nThe file is saved in the same directory as {NAME}."
                    ),
                })
                .width(Length::Fill),
            ]
            .padding(20);

            let file_row = row![text(EXPORT_FILE_NAME).style(style::Text::Commentary)].padding(20);

            let modal_btn_row = row![
                Space::new().width(Length::Fill).height(Length::Shrink),
                button(text(lang.pick("Закрыть", "Close")).width(Length::Shrink))
                    .width(Length::Shrink)
                    .on_press(Message::ModalHide),
                Space::new().width(Length::Fill).height(Length::Shrink),
            ];

            let ctn = container(column![title, text_box, file_row, modal_btn_row])
                .height(Length::Shrink)
                .width(500)
                .padding(10)
                .style(style::Container::Frame);

            return Modal::new(content.padding(10), ctn)
                .on_blur(Message::ModalHide)
                .into();
        }

        if let Some(err) = &self.error_modal {
            error_view(err, content, self.copy_confirmation, lang).into()
        } else {
            container(content).height(Length::Fill).padding(10).into()
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Modal construction is verbose by nature"
    )]
    fn apply_selection_modal(
        &self,
        device: &Phone,
        settings: &Settings,
        packages: &[PackageRow],
    ) -> Element<'_, Message, Theme, Renderer> {
        const PACK_NO_USER_MSG: &str = "`selected_packages` implies a user must be selected";
        let lang = settings.lang;

        // 5 element slice is cheap
        let mut summaries = Removal::CATEGORIES.map(SummaryEntry::from);
        for p in packages.iter().filter(|p| p.selected) {
            let summary = &mut summaries[p.removal as usize];
            match p.state {
                PackageState::Uninstalled | PackageState::Disabled => summary.restore += 1,
                _ => summary.discard += 1,
            }
        }

        let radio_btn_users = device.user_list.iter().filter(|&u| !u.protected).fold(
            row![].spacing(10),
            |row, &user| {
                row.push(
                    radio(
                        format!("{}", user.clone()),
                        user,
                        self.selected_user,
                        Message::ModalUserSelected,
                    )
                    .size(24),
                )
            },
        );

        let title_ctn = container(
            row![text(lang.pick("Проверка выбранных пакетов", "Review your selection")).size(24)]
                .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .style(style::Container::Frame)
        .padding([10, 0])
        .center_y(Length::Shrink)
        .center_x(Length::Fill);

        let users_ctn = container(radio_btn_users)
            .padding(10)
            .center_x(Length::Shrink)
            .style(style::Container::Frame);

        let explaination_ctn = container(
            row![
                text(lang.pick(
                    "Действие для выбранного профиля будет применено ко всем остальным профилям",
                    "The action for the selected user will be applied to all other users",
                ))
                .style(style::Text::Danger),
                tooltip(
                    text("\u{EA0C}")
                        .font(ICONS)
                        .width(22)
                        .align_x(alignment::Horizontal::Center)
                        .style(style::Text::Commentary),
                    lang.pick(
                        "Например, если выбрать польз. 0 и пометить пакет на удаление,\n\
                        а у польз. 10 этот же пакет отключён — он будет удалён у обоих пользователей.",
                        "e.g. if you select user 0 and mark a package for removal,\n\
                        and user 10 has it disabled, it will be removed for both users.",
                    ),
                    tooltip::Position::Top,
                )
                .gap(20)
                .padding(10)
                .style(style::Container::Tooltip)
            ]
            .spacing(10),
        )
        .center_x(Length::Shrink)
        .padding(10)
        .style(style::Container::BorderedFrame);

        let modal_btn_row = row![
            button(text(lang.pick("Отмена", "Cancel"))).on_press(Message::ModalHide),
            Space::new().width(Length::Fill),
            button(text(lang.pick("Применить", "Apply"))).on_press(Message::ModalValidate),
        ]
        .padding(iced::Padding {
            top: 0.0,
            right: 15.0,
            bottom: 10.0,
            left: 10.0,
        });

        let recap_view = summaries
            .iter()
            .fold(column![].spacing(6).width(Length::Fill), |col, r| {
                col.push(recap(settings, r))
            });

        let selected_pkgs_ctn = container(
            container(
                scrollable(
                    container(
                        if self
                            .selected_packages
                            .iter()
                            .any(|s| s.0 == self.selected_user.expect(PACK_NO_USER_MSG).index)
                        {
                            self.selected_packages
                                .iter()
                                .filter(|s| {
                                    s.0 == self.selected_user.expect(PACK_NO_USER_MSG).index
                                })
                                .fold(
                                    column![].spacing(6).width(Length::Shrink),
                                    |col, selection| {
                                        col.push(
                                            row![
                                                row![text(removal_label(
                                                    self.phone_packages[selection.0][selection.1]
                                                        .removal,
                                                    lang
                                                ))]
                                                .width(135),
                                                row![text(list_label(
                                                    self.phone_packages[selection.0][selection.1]
                                                        .list,
                                                    lang
                                                ))]
                                                .width(110),
                                                row![text(
                                                    self.phone_packages[selection.0][selection.1]
                                                        .name
                                                        .clone()
                                                ),]
                                                .width(460),
                                                row![match self.phone_packages[selection.0]
                                                    [selection.1]
                                                    .state
                                                {
                                                    PackageState::Enabled =>
                                                        if settings.device.disable_mode {
                                                            text(lang.pick("Отключить", "Disable"))
                                                                .style(style::Text::Danger)
                                                        } else {
                                                            text(lang.pick("Удалить", "Uninstall"))
                                                                .style(style::Text::Danger)
                                                        },
                                                    PackageState::Disabled =>
                                                        text(lang.pick("Включить", "Enable"))
                                                            .style(style::Text::Ok),
                                                    PackageState::Uninstalled =>
                                                        text(lang.pick("Восстановить", "Restore"))
                                                            .style(style::Text::Ok),
                                                    PackageState::All =>
                                                        text(lang.pick("Невозможно", "Impossible"))
                                                            .style(style::Text::Danger),
                                                },]
                                                .width(110),
                                            ]
                                            .width(Length::Shrink)
                                            .spacing(16),
                                        )
                                    },
                                )
                        } else {
                            column![text(lang.pick(
                                "Для этого профиля не выбрано ни одного пакета",
                                "No packages selected for this user",
                            ))]
                            .align_x(Alignment::Center)
                            .width(Length::Fill)
                        },
                    )
                    .padding(10)
                    .width(Length::Shrink)
                    .style(style::Container::Invisible),
                )
                .direction(Direction::Both {
                    vertical: Scrollbar::default(),
                    horizontal: Scrollbar::default(),
                })
                .style(style::Scrollable::Description),
            )
            .width(Length::Fill)
            .style(style::Container::Frame),
        )
        .width(Length::Fill)
        .max_height(150)
        .padding([0, 10]);

        container(
            if device.user_list.iter().filter(|&u| !u.protected).count() > 1
                && settings.device.multi_user_mode
            {
                column![
                    title_ctn,
                    users_ctn,
                    row![explaination_ctn].padding([0, 10]),
                    container(recap_view).padding(10),
                    selected_pkgs_ctn,
                    modal_btn_row,
                ]
                .spacing(10)
                .align_x(Alignment::Center)
            } else if !settings.device.multi_user_mode {
                column![
                    title_ctn,
                    users_ctn,
                    container(recap_view).padding(10),
                    selected_pkgs_ctn,
                    modal_btn_row,
                ]
                .spacing(10)
                .align_x(Alignment::Center)
            } else {
                column![
                    title_ctn,
                    container(recap_view).padding(10),
                    selected_pkgs_ctn,
                    modal_btn_row,
                ]
                .spacing(10)
                .align_x(Alignment::Center)
            },
        )
        .width(940)
        .height(Length::Shrink)
        .max_height(700)
        .style(style::Container::Background)
        .into()
    }

    fn filter_package_lists(&mut self) {
        let user_index = self.selected_user.unwrap_or_default().index;
        let Some(user_pkgs) = self.phone_packages.get(user_index) else {
            self.filtered_packages.clear();
            return;
        };

        let has_risk_filter = self.active_filters.iter().any(|f| {
            matches!(
                f,
                QuickFilter::Safe
                    | QuickFilter::Caution
                    | QuickFilter::Danger
                    | QuickFilter::Unlisted
            )
        });
        let has_source_filter = self
            .active_filters
            .iter()
            .any(|f| matches!(f, QuickFilter::Oem | QuickFilter::Google));
        let only_disabled = self.active_filters.contains(&QuickFilter::Disabled);
        let only_deletable = self.active_filters.contains(&QuickFilter::Deletable);

        self.filtered_packages = user_pkgs
            .iter()
            // we must filter the indices associated with pack-rows,
            // that's why `enumerate` is before `filter`.
            .enumerate()
            .filter(|(_, p)| {
                if p.permanently_deleted {
                    return false;
                }
                let matches_risk = !has_risk_filter
                    || (self.active_filters.contains(&QuickFilter::Safe)
                        && p.removal == Removal::Recommended)
                    || (self.active_filters.contains(&QuickFilter::Caution)
                        && matches!(p.removal, Removal::Advanced | Removal::Expert))
                    || (self.active_filters.contains(&QuickFilter::Danger)
                        && p.removal == Removal::Unsafe)
                    || (self.active_filters.contains(&QuickFilter::Unlisted)
                        && (p.removal == Removal::Unlisted || p.list == UadList::Unlisted));
                let matches_source = !has_source_filter
                    || (self.active_filters.contains(&QuickFilter::Oem) && p.list == UadList::Oem)
                    || (self.active_filters.contains(&QuickFilter::Google)
                        && p.list == UadList::Google);
                let matches_disabled = !only_disabled
                    || matches!(p.state, PackageState::Disabled | PackageState::Uninstalled);
                let matches_deletable = !only_deletable || p.is_deletable;
                let matches_hidden = if self.hide_disabled && !only_disabled && !only_deletable {
                    p.state == PackageState::Enabled
                } else {
                    true
                };
                let matches_query = self.input_value.is_empty()
                    || matches_search(&p.name, &self.input_value, Some(&p.description))
                    || (!p.description_en.is_empty()
                        && matches_search(&p.name, &self.input_value, Some(&p.description_en)));
                matches_risk
                    && matches_source
                    && matches_disabled
                    && matches_deletable
                    && matches_hidden
                    && matches_query
            })
            .map(|(i, _)| i)
            .collect();
    }

    fn build_package_rows(
        uad_list: &PackageHashMap,
        en_list: &PackageHashMap,
        device_serial: &str,
        user_id: Option<u16>,
    ) -> Vec<PackageRow> {
        let (core_pkgs, deletable_ids) =
            fetch_packages_with_deletable(uad_list, device_serial, user_id);
        core_pkgs
            .into_iter()
            .map(|core| {
                let mut row = PackageRow::from(&core);
                row.is_deletable = deletable_ids.contains(&row.name);
                if let Some(en_pkg) = en_list.get(&row.name) {
                    row.description_en.clone_from(&en_pkg.description);
                }
                if let Some(ru_pkg) = uad_list.get(&row.name) {
                    row.dependencies.clone_from(&ru_pkg.dependencies);
                    row.needed_by.clone_from(&ru_pkg.needed_by);
                }
                row
            })
            .collect()
    }

    fn load_packages(
        uad_list: &PackageHashMap,
        device_serial: &str,
        user_list: &[User],
    ) -> Vec<Vec<PackageRow>> {
        let en_list = load_en_debloat_lists();
        if user_list.len() <= 1 {
            vec![Self::build_package_rows(
                uad_list,
                &en_list,
                device_serial,
                None,
            )]
        } else {
            user_list
                .iter()
                .map(|user| {
                    Self::build_package_rows(uad_list, &en_list, device_serial, Some(user.id))
                })
                .collect()
        }
    }

    fn init_apps_view(remote: bool, phone: &Phone) -> (PackageHashMap, UadListState) {
        let uad_lists = load_debloat_lists(remote);
        match uad_lists {
            Ok(list) => {
                if phone.adb_id.is_empty() {
                    warn!("AppsView ready but no phone found");
                }
                (list, UadListState::Done)
            }
            Err(local_list) => {
                error!(
                    "Error loading remote debloat list for the phone. Fallback to embedded (and outdated) list"
                );
                (local_list, UadListState::Failed)
            }
        }
    }

    // === Split handlers to keep update short ===
    fn on_modal_hide(&mut self) -> Task<Message> {
        self.selection_modal = false;
        self.confirm_delete_modal = None;
        self.error_modal = None;
        self.export_modal = false;
        Task::none()
    }

    fn on_confirm_permanent_delete(&mut self, selected_device: &Phone) -> Task<Message> {
        let Some((i_user, i_package)) = self.confirm_delete_modal.take() else {
            return Task::none();
        };
        let Some(pkg_name) = self
            .phone_packages
            .get(i_user)
            .and_then(|pkgs| pkgs.get(i_package))
            .map(|p| p.name.clone())
        else {
            return Task::none();
        };
        let serial = selected_device.adb_id.clone();
        Task::perform(
            async move { permanent_uninstall_package(&pkg_name, &serial) },
            move |result| Message::PermanentDeleteFinished {
                i_user,
                i_package,
                result,
            },
        )
    }

    fn on_permanent_delete_finished(
        &mut self,
        i_user: usize,
        i_package: usize,
        result: Result<String, AdbError>,
    ) -> Task<Message> {
        match result {
            Ok(_) => {
                for pkgs in &mut self.phone_packages {
                    if let Some(pkg) = pkgs.get_mut(i_package) {
                        pkg.state = PackageState::Uninstalled;
                        pkg.is_deletable = false;
                        pkg.permanently_deleted = true;
                        pkg.selected = false;
                    }
                }
                self.selected_packages.retain(|&(_, idx)| idx != i_package);
                Self::filter_package_lists(self);
                let _ = i_user;
            }
            Err(AdbError::Generic(err)) => {
                self.error_modal = Some(err);
            }
        }
        Task::none()
    }

    fn on_modal_validate(
        &mut self,
        settings: &Settings,
        selected_device: &mut Phone,
    ) -> Task<Message> {
        self.fallback_notifications.clear();
        let mut commands = vec![];
        self.selected_packages.sort_unstable();
        self.selected_packages.dedup();
        for selection in &self.selected_packages {
            commands.append(&mut build_action_pkg_commands(
                &self.phone_packages,
                selected_device,
                &settings.device,
                *selection,
            ));
        }
        self.selection_modal = false;
        Task::batch(commands)
    }

    fn on_restoring_device(&mut self, output: Result<PackageInfo, AdbError>) -> Task<Message> {
        let i_user = self.selected_user.unwrap_or_default().index;
        if let Ok(p) = output {
            self.loading_state =
                LoadingState::RestoringDevice(self.phone_packages[i_user][p.index].name.clone());
        } else {
            self.loading_state = LoadingState::RestoringDevice("Error [TODO]".to_string());
        }
        Task::none()
    }

    fn on_load_uad_list(&mut self, remote: bool, selected_device: &Phone) -> Task<Message> {
        info!("{:-^65}", "-");
        info!(
            "ANDROID_SDK: {} | DEVICE: {}",
            selected_device.android_sdk, selected_device.model
        );
        info!("{:-^65}", "-");
        self.loading_state = LoadingState::DownloadingList;
        let phone = selected_device.clone();
        Task::perform(
            async move { Self::init_apps_view(remote, &phone) },
            Message::LoadPhonePackages,
        )
    }

    fn on_load_phone_packages(
        &mut self,
        payload: (PackageHashMap, UadListState),
        selected_device: &Phone,
        list_update_state: &mut UadListState,
    ) -> Task<Message> {
        let (uad_list, list_state) = payload;
        self.loading_state = LoadingState::LoadingPackages;
        self.uad_lists.clone_from(&uad_list);
        *list_update_state = list_state;
        let device_serial = selected_device.adb_id.clone();
        let user_list = selected_device.user_list.clone();
        Task::perform(
            async move { Self::load_packages(&uad_list, &device_serial, &user_list) },
            Message::ApplyFilters,
        )
    }

    fn on_apply_filters(&mut self, packages: Vec<Vec<PackageRow>>) -> Task<Message> {
        let i_user = self.selected_user.unwrap_or_default().index;
        self.phone_packages = packages;
        self.filtered_packages = (0..self.phone_packages[i_user].len()).collect();
        self.active_filters = BTreeSet::from([QuickFilter::Safe]);
        self.hide_disabled = true;
        self.selected_user = Some(User::default());
        self.fallback_notifications.clear();
        Self::filter_package_lists(self);
        self.loading_state = LoadingState::Ready;
        Task::none()
    }

    fn on_toggle_select_all_in_filter(
        &mut self,
        settings: &Settings,
        selected_device: &Phone,
    ) -> Task<Message> {
        let i_user = self.selected_user.unwrap_or_default().index;
        let target_indices = self.selectable_filter_indices(settings, i_user);
        if target_indices.is_empty() {
            return Task::none();
        }

        let select = !target_indices.iter().all(|&i| {
            self.phone_packages
                .get(i_user)
                .and_then(|pkgs| pkgs.get(i))
                .is_some_and(|p| p.selected)
        });

        for i_pkg in target_indices {
            if settings.device.multi_user_mode {
                for u in selected_device.user_list.iter().filter(|&u| !u.protected) {
                    if let Some(pkg) = self
                        .phone_packages
                        .get_mut(u.index)
                        .and_then(|pkgs| pkgs.get_mut(i_pkg))
                    {
                        pkg.selected = select;
                        if select {
                            if !self.selected_packages.contains(&(u.index, i_pkg)) {
                                self.selected_packages.push((u.index, i_pkg));
                            }
                        } else {
                            self.selected_packages.retain(|&x| x != (u.index, i_pkg));
                        }
                    }
                }
            } else if let Some(pkg) = self
                .phone_packages
                .get_mut(i_user)
                .and_then(|pkgs| pkgs.get_mut(i_pkg))
            {
                pkg.selected = select;
                if select {
                    if !self.selected_packages.contains(&(i_user, i_pkg)) {
                        self.selected_packages.push((i_user, i_pkg));
                    }
                } else {
                    self.selected_packages.retain(|&x| x != (i_user, i_pkg));
                }
            }
        }
        Task::none()
    }

    fn on_search_input_changed(&mut self, letter: String) -> Task<Message> {
        self.input_value = letter;
        Self::filter_package_lists(self);
        Task::none()
    }

    fn on_quick_filter_selected(&mut self, filter: QuickFilter) -> Task<Message> {
        if filter == QuickFilter::All {
            self.active_filters.clear();
        } else if !self.active_filters.remove(&filter) {
            self.active_filters.insert(filter);
            if filter == QuickFilter::Disabled {
                // Auto-show disabled packages when explicitly activating Disabled filter.
                self.hide_disabled = false;
            }
        }
        Self::filter_package_lists(self);
        Task::none()
    }

    fn on_toggle_hide_disabled(&mut self, hide: bool) -> Task<Message> {
        self.hide_disabled = hide;
        if hide {
            self.active_filters.remove(&QuickFilter::Disabled);
        }
        Self::filter_package_lists(self);
        Task::none()
    }

    fn on_list_row(
        &mut self,
        i_package: usize,
        row_message: &RowMessage,
        settings: &Settings,
        selected_device: &mut Phone,
    ) -> Task<Message> {
        let i_user = self.selected_user.unwrap_or_default().index;
        #[expect(unused_must_use, reason = "side-effect")]
        {
            self.phone_packages[i_user][i_package]
                .update(row_message)
                .map(move |row_message| Message::List(i_package, row_message));
        }

        let package = &mut self.phone_packages[i_user][i_package];

        match *row_message {
            RowMessage::ToggleSelection(toggle) => {
                if package.removal == Removal::Unsafe && !settings.general.expert_mode {
                    package.selected = false;
                    return Task::none();
                }

                if settings.device.multi_user_mode {
                    for u in selected_device.user_list.iter().filter(|&u| !u.protected) {
                        if let Some(pkg) = self
                            .phone_packages
                            .get_mut(u.index)
                            .and_then(|pkgs| pkgs.get_mut(i_package))
                        {
                            pkg.selected = toggle;
                            if toggle && !self.selected_packages.contains(&(u.index, i_package)) {
                                self.selected_packages.push((u.index, i_package));
                            }
                        }
                    }
                    if !toggle {
                        self.selected_packages.retain(|&x| x.1 != i_package);
                    }
                } else {
                    package.selected = toggle;
                    if toggle {
                        if !self.selected_packages.contains(&(i_user, i_package)) {
                            self.selected_packages.push((i_user, i_package));
                        }
                    } else {
                        self.selected_packages
                            .retain(|&x| x.1 != i_package || x.0 != i_user);
                    }
                }
                Task::none()
            }
            RowMessage::ActionPressed => {
                self.fallback_notifications.clear();
                self.phone_packages[i_user][i_package].selected = true;
                Task::batch(build_action_pkg_commands(
                    &self.phone_packages,
                    selected_device,
                    &settings.device,
                    (i_user, i_package),
                ))
            }
            RowMessage::DeletePermanently => {
                self.confirm_delete_modal = Some((i_user, i_package));
                Task::none()
            }
            RowMessage::PackagePressed => {
                let was_current = package.current;
                package.current = !was_current;
                if self.current_package_index != i_package
                    && let Some(prev) = self
                        .phone_packages
                        .get_mut(i_user)
                        .and_then(|pkgs| pkgs.get_mut(self.current_package_index))
                {
                    prev.current = false;
                }
                self.current_package_index = i_package;
                Task::none()
            }
        }
    }

    fn on_apply_action_on_selection(&mut self) -> Task<Message> {
        self.selection_modal = true;
        Task::none()
    }

    fn on_user_selected(&mut self, user: User) -> Task<Message> {
        self.selected_user = Some(user);
        self.fallback_notifications.clear();
        self.filtered_packages = (0..self.phone_packages[user.index].len()).collect();
        Self::filter_package_lists(self);
        Task::none()
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Complex verification and fallback logic"
    )]
    //this functions matches the adb command to two types, when it is a soft issue and when it is a hard issue
    // soft issue: utilizes core::sync::attempt_fallback in the case the state that wanted to be changed wasn't in fact changed
    // hard issue: does basically nothing in most cases FIXME, besides handling enabling packages.
    // also this really should be refactored, these are gigantic code blocks
    fn on_verify_and_fallback(
        &mut self,
        res: Result<PackageInfo, AdbError>,
        settings: &Settings,
        selected_device: &Phone,
    ) -> Task<Message> {
        match res {
            Ok(p) => {
                // Snapshot minimal info to move into background task
                let i_user = p.i_user;
                let index = p.index;
                let pkg_name = self.phone_packages[i_user][index].name.clone();
                let current_state = self.phone_packages[i_user][index].state;
                let wanted_state = current_state.opposite(settings.device.disable_mode);
                let before_cross_user_states = p.before_cross_user_states.clone();
                let device = selected_device.clone();
                let user_id = device.user_list[i_user].id;

                // Offload verification + potential fallback to background
                Task::perform(
                    async move {
                        // Blocking ADB calls happen here (off UI thread)
                        let actual_state_opt = uad_core::sync::verify_package_state(
                            &pkg_name,
                            device.adb_id.as_str(),
                            Some(user_id),
                        );

                        match actual_state_opt {
                            Some(actual_state) if actual_state == wanted_state => {
                                // Check cross-user behavior
                                let error_modal = uad_core::sync::detect_cross_user_behavior(
                                    &pkg_name,
                                    device.adb_id.as_str(),
                                    user_id,
                                    wanted_state,
                                    actual_state,
                                    &device,
                                    &before_cross_user_states,
                                )
                                .map(|notification| {
                                    format!(
                                        "Обнаружено межпрофильное изменение:\n\n{notification}\n\n\
                                        Это особенность прошивки производителя (OEM). \
                                        Состояние пакета для выбранного профиля успешно изменено."
                                    )
                                });

                                VerifyAndFallbackResult {
                                    i_user,
                                    index,
                                    new_state: wanted_state,
                                    notification: None,
                                    error_modal,
                                }
                            }
                            actual_state_opt => {
                                // Package doesn't exist (None) or has wrong state - try fallback
                                let actual_state =
                                    actual_state_opt.unwrap_or(PackageState::Uninstalled);
                                // Create CorePackage for fallback
                                let core_package = uad_core::sync::CorePackage {
                                    name: pkg_name.clone(),
                                    description: String::new(),
                                    removal: Removal::All,
                                    state: current_state,
                                    list: UadList::Unlisted,
                                };
                                let fallback_result = uad_core::sync::attempt_fallback(
                                    &core_package,
                                    wanted_state,
                                    actual_state,
                                    device.user_list[i_user],
                                    &device,
                                );

                                let state_description = match actual_state_opt {
                                    Some(PackageState::Uninstalled) => "остался удалён",
                                    Some(PackageState::Disabled) => "оказался отключён",
                                    Some(PackageState::Enabled) => "остался включён",
                                    Some(PackageState::All) => {
                                        "получил неожиданное состояние (ошибка определения)"
                                    }
                                    None => "отсутствует на устройстве",
                                };

                                let (notification, new_state) = match fallback_result {
                                    Ok(fallback_action) => (
                                        Some(format!(
                                            "Пакет «{pkg_name}» должен был быть {}, но в итоге {state_description}. Запасное действие: {fallback_action}",
                                            match wanted_state {
                                                PackageState::Uninstalled => "удалён",
                                                PackageState::Disabled => "отключён",
                                                PackageState::Enabled => "включён",
                                                PackageState::All => "изменён",
                                            },
                                        )),
                                        actual_state,
                                    ),
                                    Err(err) => (
                                        Some(format!(
                                            "Не удалось подтвердить состояние «{pkg_name}»: {err}"
                                        )),
                                        current_state, // no change if fallback failed
                                    ),
                                };

                                VerifyAndFallbackResult {
                                    i_user,
                                    index,
                                    new_state,
                                    notification,
                                    error_modal: None,
                                }
                            }
                        }
                    },
                    Message::VerifyAndFallbackFinished,
                )
            }

            //this is an example of how errors should be done, this is hard to implement however.
            // Err(AdbError::SecurityException(err)) => {

            // }
            //FIXME: this has to be changed as soon as possible, generic errors are bad practice
            // keep in mind most solutions to hard errors like this are going to be hacky
            // and weird.
            Err(AdbError::Generic(err)) => {
                // this is such a hacky solution
                if err.contains("Shell cannot change component state") {
                    // look for the "pm enable --user " to get the command
                    if let Some(start_index) = err.find("pm enable --user ") {
                        // slice the string starting from the end of the prefix
                        let remainder = &err[start_index + "pm enable --user ".len()..];
                        // split by whitespace to get the arguments: [ID, PACKAGE, ...]
                        let parts: Vec<&str> = remainder.split_whitespace().collect();

                        if parts.len() >= 2 {
                            let user_id_str = parts[0];
                            let pkg_name_str = parts[1];

                            let found_user = selected_device
                                .user_list
                                .iter()
                                .enumerate()
                                .find(|(_, u)| u.id.to_string() == user_id_str);

                            if let Some((i_user, user_ref)) = found_user {
                                // find the package index
                                let found_pkg = self.phone_packages[i_user]
                                    .iter()
                                    .enumerate()
                                    .find(|(_, p)| p.name == pkg_name_str);

                                if let Some((index, _)) = found_pkg {
                                    let user = *user_ref;
                                    let device = selected_device.clone();
                                    let pkg_name = pkg_name_str.to_string();

                                    // fallback task
                                    return Task::perform(
                                        async move {
                                            let temp_pkg = uad_core::sync::CorePackage {
                                                name: pkg_name.clone(),
                                                description: String::new(),
                                                removal: Removal::All,
                                                state: PackageState::Disabled,
                                                list: UadList::Unlisted,
                                            };

                                            // get uninstall command
                                            let uninstall_cmds =
                                                uad_core::sync::apply_pkg_state_commands(
                                                    &temp_pkg,
                                                    PackageState::Uninstalled,
                                                    user,
                                                    &device,
                                                );

                                            if let Some(cmd) = uninstall_cmds.first() {
                                                let _ = uad_core::sync::run_adb_shell_action(
                                                    &device.adb_id,
                                                    cmd,
                                                );
                                            }

                                            // reinstall/enable
                                            let temp_pkg_uninstalled =
                                                uad_core::sync::CorePackage {
                                                    name: pkg_name.clone(),
                                                    description: String::new(),
                                                    removal: Removal::All,
                                                    state: PackageState::Uninstalled,
                                                    list: UadList::Unlisted,
                                                };

                                            let enable_cmds =
                                                uad_core::sync::apply_pkg_state_commands(
                                                    &temp_pkg_uninstalled,
                                                    PackageState::Enabled,
                                                    user,
                                                    &device,
                                                );

                                            // lets enable the new package
                                            if let Some(cmd) = enable_cmds.first() {
                                                let _ = uad_core::sync::run_adb_shell_action(
                                                    &device.adb_id,
                                                    cmd,
                                                );
                                            }

                                            //verifies the final state for thread confirmation
                                            let actual_state =
                                                uad_core::sync::verify_package_state(
                                                    &pkg_name,
                                                    &device.adb_id,
                                                    Some(user.id),
                                                )
                                                .unwrap_or(PackageState::Uninstalled);
                                            VerifyAndFallbackResult {
                                                i_user,
                                                index,
                                                new_state: actual_state,
                                                notification: Some(format!(
                                                    "Attempted recovery for {pkg_name}"
                                                )),
                                                error_modal: None,
                                            }
                                        },
                                        Message::VerifyAndFallbackFinished,
                                    );
                                }
                            }
                        }
                    }
                }

                // Fallthrough: default error handling if parsing failed or unrelated error
                self.error_modal = Some(err);
                Task::none()
            }
        }
    }

    fn on_modal_user_selected(
        &mut self,
        user: User,
        settings: &mut Settings,
        selected_device: &mut Phone,
        list_update_state: &mut UadListState,
    ) -> Task<Message> {
        self.selected_user = Some(user);
        self.update(
            settings,
            selected_device,
            list_update_state,
            Message::UserSelected(user),
        )
    }

    fn on_clear_selected_packages(&mut self) -> Task<Message> {
        for user_pkgs in &mut self.phone_packages {
            for pkg in user_pkgs {
                pkg.selected = false;
            }
        }
        self.selected_packages = Vec::new();
        Task::none()
    }

    fn on_adb_satisfied(&mut self, result: bool) -> Task<Message> {
        self.adb_status = Some(result);
        Task::none()
    }

    fn on_update_failed(&mut self) -> Task<Message> {
        self.loading_state = LoadingState::FailedToUpdate;
        Task::none()
    }

    fn on_go_to_url(url: PathBuf) -> Task<Message> {
        open_url(url);
        Task::none()
    }

    fn on_export_selection(&mut self) -> Task<Message> {
        let i_user = self.selected_user.unwrap_or_default().index;
        let package_names: Vec<String> = self.phone_packages[i_user]
            .iter()
            .filter(|p| p.selected)
            .map(|p| p.name.clone())
            .collect();
        Task::perform(
            async move { export_selection(&package_names) },
            Message::SelectionExported,
        )
    }

    fn on_selection_exported(&mut self, export: Result<bool, String>) -> Task<Message> {
        match export {
            Ok(_) => self.export_modal = true,
            Err(err) => error!("Failed to export current selection: {err:?}"),
        }
        Task::none()
    }

    fn on_copy_error(&mut self, err: String) -> Task<Message> {
        self.copy_confirmation = true;
        Task::batch(vec![
            iced::clipboard::write::<Message>(err),
            Task::perform(
                // intentional delay
                async { std::thread::sleep(std::time::Duration::from_secs(1)) },
                |()| Message::HideCopyConfirmation,
            ),
        ])
    }

    fn on_hide_copy_confirmation(&mut self) -> Task<Message> {
        self.copy_confirmation = false;
        Task::none()
    }
}

impl List {
    fn on_dismiss_fallback_notifications(&mut self) -> Task<Message> {
        self.fallback_notifications.clear();
        Task::none()
    }
}
fn detect_device_oem_label(
    device_model: &str,
    packages: &[PackageRow],
    lang: Lang,
) -> &'static str {
    let m = device_model.to_lowercase();
    if m.contains("samsung") || m.starts_with("sm-") {
        return "Samsung / One UI";
    }
    if m.contains("oneplus") || m.starts_with("cph") || m.starts_with("le") {
        return "OnePlus / ColorOS";
    }
    if m.contains("xiaomi") || m.contains("redmi") || m.contains("poco") {
        return "Xiaomi / HyperOS";
    }
    if m.contains("huawei") || m.contains("honor") {
        return "Huawei / Honor";
    }
    let mut samsung_hits = 0usize;
    let mut oplus_hits = 0usize;
    let mut xiaomi_hits = 0usize;
    let mut huawei_hits = 0usize;
    for p in packages.iter().filter(|p| p.list == UadList::Oem) {
        let id = p.name.to_lowercase();
        if id.contains("samsung") || id.contains("sec.") || id.contains("knox") {
            samsung_hits += 1;
        } else if id.contains("oplus")
            || id.contains("coloros")
            || id.contains("oneplus")
            || id.contains("heytap")
        {
            oplus_hits += 1;
        } else if id.contains("miui") || id.contains("xiaomi") || id.contains("redmi") {
            xiaomi_hits += 1;
        } else if id.contains("huawei") || id.contains("honor") {
            huawei_hits += 1;
        }
    }
    let best = [
        (samsung_hits, "Samsung / One UI"),
        (oplus_hits, "OnePlus / ColorOS"),
        (xiaomi_hits, "Xiaomi / HyperOS"),
        (huawei_hits, "Huawei / Honor"),
    ]
    .into_iter()
    .max_by_key(|(hits, _)| *hits);
    match best {
        Some((hits, label)) if hits > 0 => label,
        _ => lang.pick("Производитель", "OEM"),
    }
}

fn confirm_permanent_delete_modal<'a>(
    pkg: &'a PackageRow,
    content: Column<'a, Message, Theme, Renderer>,
    lang: Lang,
) -> Modal<'a, Message, Theme, Renderer> {
    let title = container(
        row![
            text(lang.pick(
                "⚠️ Удаление приложения навсегда",
                "⚠️ Permanent App Removal",
            ))
            .size(22)
            .style(style::Text::Danger),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .style(style::Container::Frame)
    .padding([10, 14]);

    let body = column![
        text(&pkg.name)
            .size(14)
            .style(style::Text::Color(Color::from_rgb8(0x81, 0x8C, 0xF8))),
        text(lang.pick(
            "Приложение будет полностью удалено с устройства (pm uninstall).",
            "This application will be permanently uninstalled from your device (pm uninstall).",
        ))
        .size(15),
        container(
            text(lang.pick(
                "Восстановить его через вкладку «Отключено сейчас» или из резервной копии будет невозможно — потребуется заново скачивать или устанавливать APK вручную.",
                "It cannot be restored via the Disabled list or from backups — you would need to reinstall the APK manually.",
            ))
            .size(13),
        )
        .padding(12)
        .width(Length::Fill)
        .style(style::Container::WarningBanner),
    ]
    .spacing(10)
    .padding(16);

    let btn_row = row![
        button(
            text(lang.pick("Отмена", "Cancel"))
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(style::Button::Pill(false))
        .on_press(Message::ModalHide),
        button(
            text(lang.pick("Да, удалить навсегда", "Yes, delete forever"))
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(style::Button::UninstallPackage)
        .on_press(Message::ConfirmPermanentDelete),
    ]
    .spacing(10)
    .padding([0, 16]);

    let modal_card = container(column![title, body, btn_row].spacing(8))
        .width(560)
        .height(Length::Shrink)
        .padding(12)
        .style(style::Container::Background);

    Modal::new(content, modal_card).on_blur(Message::ModalHide)
}

fn error_view<'a>(
    error: &'a str,
    content: Column<'a, Message, Theme, Renderer>,
    copy_confirmation: bool,
    lang: Lang,
) -> Modal<'a, Message, Theme, Renderer> {
    let title_ctn = container(
        row![text(lang.pick("Ошибка операции ADB", "Failed to perform ADB operation")).size(24)]
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .style(style::Container::Frame)
    .padding([10, 0])
    .center_y(Length::Shrink)
    .center_x(Length::Shrink);

    let modal_btn_row = row![
        button(
            text(if copy_confirmation {
                lang.pick("Скопировано!", "Copied!")
            } else {
                lang.pick("Копировать ошибку", "Copy error")
            })
            .width(Length::Fill)
            .align_x(alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .on_press_maybe(if copy_confirmation {
            None
        } else {
            Some(Message::CopyError(error.to_string()))
        })
        .style(style::Button::Primary),
        button(
            text(lang.pick("Закрыть", "Close"))
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .on_press(Message::ModalHide)
    ]
    .padding(iced::Padding {
        top: 10.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    });

    let text_box = scrollable(text(error).width(Length::Fill)).height(400);

    let ctn = container(column![title_ctn, text_box, modal_btn_row])
        .height(Length::Shrink)
        .max_height(700)
        .padding(10)
        .style(style::Container::Frame);

    Modal::new(content, ctn).on_blur(Message::ModalHide)
}

fn adb_missing_view<'a>(lang: Lang) -> Element<'a, Message, Theme, Renderer> {
    let title = text(lang.pick("ADB не найден в системе", "ADB was not found"))
        .size(24)
        .style(style::Text::Danger);

    let subtitle = text(lang.pick(
        "Для работы с Android-устройством программе требуется утилита adb (Android Platform-Tools).",
        "Android Debug Bridge (adb / adb.exe) is required to communicate with your phone.",
    ))
    .size(15);

    let details = column![
        text(lang.pick(
            "• Windows: скачайте Android Platform-Tools и положите папку platform-tools рядом с программой — либо запустите start_windows.bat (скачает автоматически).",
            "• Windows: download Android Platform-Tools and place the platform-tools folder next to the app, or run start_windows.bat to download it automatically.",
        ))
        .size(14)
        .style(style::Text::Commentary),
        text(lang.pick(
            "• macOS: выполните  brew install android-platform-tools  или запустите  Start Android Debloat Studio.command.",
            "• macOS: run  brew install android-platform-tools  or launch via Start Android Debloat Studio.command.",
        ))
        .size(14)
        .style(style::Text::Commentary),
        text(lang.pick(
            "• USB-драйверы (Windows): если телефон не виден по кабелю после установки adb, установите USB-драйвер производителя или подключитесь по Wi-Fi ADB.",
            "• USB drivers (Windows): if your phone is still not detected over USB, install the OEM USB driver or connect via Wireless ADB.",
        ))
        .size(14)
        .style(style::Text::Commentary),
    ]
    .spacing(8);

    let actions = row![
        button(text(lang.pick("Проверить снова", "Check again")).size(14))
            .padding([8, 16])
            .style(style::Button::Primary)
            .on_press(Message::RetryAdbCheck),
        button(text(lang.pick("Скачать Platform-Tools", "Download Platform-Tools")).size(14))
            .padding([8, 16])
            .style(style::Button::Pill(false))
            .on_press(Message::GoToUrl(PathBuf::from(
                "https://developer.android.com/tools/releases/platform-tools",
            ))),
        button(text(lang.pick("Открыть обучение", "Open guide")).size(14))
            .padding([8, 16])
            .style(style::Button::Pill(false))
            .on_press(Message::OpenOnboarding),
    ]
    .spacing(10);

    let card = container(
        column![title, subtitle, details, actions]
            .spacing(14)
            .align_x(Alignment::Start),
    )
    .max_width(720)
    .padding(24)
    .style(style::Container::Frame);

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(20)
        .into()
}

fn no_device_view<'a>(lang: Lang) -> Element<'a, Message, Theme, Renderer> {
    let title = text(lang.pick("Смартфон не подключён", "No device connected")).size(24);
    let subtitle = text(lang.pick(
        "ADB готов к работе, но подключённых телефонов пока не обнаружено.",
        "ADB is ready, but no authorized Android devices are currently connected.",
    ))
    .size(15)
    .style(style::Text::Commentary);

    let steps = column![
        text(lang.pick(
            "1. Откройте на телефоне: Настройки → О телефоне и нажмите 7 раз на «Номер сборки».",
            "1. On your phone: Settings → About phone → tap Build number 7 times.",
        ))
        .size(14),
        text(lang.pick(
            "2. Зайдите в «Для разработчиков» и включите «Отладка по USB» (или «Беспроводная отладка»).",
            "2. Open Developer options and enable USB Debugging (or Wireless debugging).",
        ))
        .size(14),
        text(lang.pick(
            "3. Подключите кабель в режиме «Передача файлов» и подтвердите окно «Разрешить отладку» на телефоне.",
            "3. Connect via USB (File Transfer mode) and accept the 'Allow USB debugging' prompt on the phone.",
        ))
        .size(14),
        text(lang.pick(
            "Подсказка (Windows): если телефон не определяется по USB, установите USB-драйвер производителя или подключитесь по Wi-Fi.",
            "Tip (Windows): if USB detection fails, install the manufacturer's USB driver or use Wireless ADB.",
        ))
        .size(13)
        .style(style::Text::Commentary),
    ]
    .spacing(8);

    let actions = row![
        button(text(lang.pick("Обновить устройства", "Refresh devices")).size(14))
            .padding([8, 16])
            .style(style::Button::Primary)
            .on_press(Message::RetryAdbCheck),
        button(text(lang.pick("Показать обучение", "Show guide")).size(14))
            .padding([8, 16])
            .style(style::Button::Pill(false))
            .on_press(Message::OpenOnboarding),
    ]
    .spacing(10);

    let card = container(
        column![title, subtitle, steps, actions]
            .spacing(14)
            .align_x(Alignment::Start),
    )
    .max_width(720)
    .padding(24)
    .style(style::Container::Frame);

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(20)
        .into()
}

fn waiting_view<'a>(
    displayed_text: &(impl ToString + ?Sized),
    btn: Option<button::Button<'a, Message, Theme, Renderer>>,
    text_style: impl Fn(&Theme) -> iced::widget::text::Style + 'a,
) -> Element<'a, Message, Theme, Renderer> {
    let col = column![]
        .spacing(10)
        .align_x(Alignment::Center)
        .push(text(displayed_text.to_string()).style(text_style).size(20));

    let col = match btn {
        Some(btn) => col.push(btn.style(style::Button::Primary).padding([5, 10])),
        None => col,
    };

    container(col)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_y(Length::Fill)
        .center_x(Length::Fill)
        .style(style::Container::Frame)
        .into()
}

fn build_action_pkg_commands(
    packages: &[Vec<PackageRow>],
    device: &Phone,
    settings: &DeviceSettings,
    selection: (usize, usize),
) -> Vec<Task<Message>> {
    let pkg = &packages[selection.0][selection.1];
    let wanted_state = pkg.state.opposite(settings.disable_mode);

    let mut commands = vec![];
    for u in device.user_list.iter().filter(|&&u| {
        !u.protected
            && packages
                .get(u.index)
                .and_then(|user_pkgs| user_pkgs.get(selection.1))
                .is_some_and(|row_pkg| {
                    // Only apply to users where package is explicitly selected
                    // OR if multi_user_mode is enabled AND this is the initiating user
                    row_pkg.selected || (settings.multi_user_mode && u.index == selection.0)
                })
    }) {
        let u_pkg = &packages[u.index][selection.1];
        let wanted_state = if settings.multi_user_mode {
            wanted_state
        } else {
            u_pkg.state.opposite(settings.disable_mode)
        };

        let actions = apply_pkg_state_commands(&u_pkg.into(), wanted_state, *u, device);

        for (j, action) in actions.into_iter().enumerate() {
            let p_info = PackageInfo {
                i_user: u.index,
                index: selection.1,
                removal: pkg.removal.to_string(),
                // Will be filled asynchronously before running the adb action
                before_cross_user_states: vec![],
            };
            // Clone data before async block to avoid borrowing issues
            let device_serial = device.adb_id.clone();
            let package_name = u_pkg.name.clone();
            let user_id = u.id;
            let phone = device.clone();
            // In the end there is only one package state change
            // even if we run multiple adb commands
            commands.push(Task::perform(
                async move {
                    run_adb_action_with_before_states(
                        &device_serial,
                        &action,
                        p_info,
                        &package_name,
                        user_id,
                        &phone,
                    )
                },
                if j == 0 {
                    Message::VerifyAndFallback
                } else {
                    |_| Message::Nothing
                },
            ));
        }
    }
    commands
}

fn run_adb_action_with_before_states(
    device_serial: &str,
    action: &str,
    mut p_info: PackageInfo,
    package_name: &str,
    target_user_id: u16,
    phone: &Phone,
) -> Result<PackageInfo, AdbError> {
    // Capture before-state in background to avoid blocking UI thread
    let before_states = uad_core::sync::capture_cross_user_states(
        package_name,
        device_serial,
        target_user_id,
        phone,
    );
    p_info.before_cross_user_states = before_states;
    // Run the ADB action
    uad_core::sync::run_adb_shell_action(device_serial, action)?;
    Ok(p_info)
}

fn recap<'a>(settings: &Settings, recap: &SummaryEntry) -> Element<'a, Message, Theme, Renderer> {
    let lang = settings.lang;
    container(
        row![
            text(removal_label(recap.category, lang))
                .size(19)
                .width(Length::FillPortion(1)),
            rule::vertical(5),
            row![
                if settings.device.disable_mode {
                    text(lang.pick("Отключить", "Disable")).style(style::Text::Danger)
                } else {
                    text(lang.pick("Удалить", "Uninstall")).style(style::Text::Danger)
                },
                Space::new().width(Length::Fill),
                text(recap.discard.to_string()).style(style::Text::Danger)
            ]
            .width(Length::FillPortion(1)),
            rule::vertical(5),
            row![
                if settings.device.disable_mode {
                    text(lang.pick("Включить", "Enable")).style(style::Text::Ok)
                } else {
                    text(lang.pick("Восстановить", "Restore")).style(style::Text::Ok)
                },
                Space::new().width(Length::Fill),
                text(recap.restore.to_string()).style(style::Text::Ok)
            ]
            .width(Length::FillPortion(1))
        ]
        .spacing(20)
        .padding(iced::Padding {
            top: 0.0,
            right: 10.0,
            bottom: 0.0,
            left: 0.0,
        })
        .width(Length::Fill)
        .align_y(Alignment::Center),
    )
    .padding(10)
    .width(Length::Fill)
    .height(45)
    .style(style::Container::Frame)
    .into()
}
