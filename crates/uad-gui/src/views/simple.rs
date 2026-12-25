use crate::i18n::{Lang, lite_category_desc, lite_category_title, parse_package_description};
use crate::style;
use crate::theme::Theme;
use crate::views::list::List as AppsView;
use crate::views::settings::Settings;
use crate::widgets::package_row::PackageRow;
use crate::widgets::text;
use iced::widget::{Space, button, checkbox, column, container, progress_bar, row, scrollable};
use iced::{Alignment, Color, Element, Length, Renderer, Task};
use std::collections::HashSet;
use uad_core::save::backup_phone;
use uad_core::sync::{
    AdbError, CorePackage, Phone, User, apply_pkg_state_commands, attempt_fallback,
    run_adb_shell_action, supports_disabling, verify_package_state,
};
use uad_core::uad_lists::{LiteCategory, Opposite, PackageState, classify_lite_package};

#[derive(Debug, Clone)]
pub struct QueueItem {
    pub i_user: usize,
    pub pkg_index: usize,
    pub name: String,
    pub title: String,
    pub category: LiteCategory,
    pub target_state: PackageState,
}

#[derive(Debug, Clone)]
pub struct ReportItem {
    pub i_user: usize,
    pub pkg_index: usize,
    pub name: String,
    pub title: String,
    pub category: LiteCategory,
    pub new_state: PackageState,
}

#[derive(Debug, Clone)]
pub struct SimpleReport {
    pub succeeded: Vec<ReportItem>,
    pub failed: Vec<(String, String)>,
    pub backup_created: bool,
    pub rolled_back: bool,
    pub is_rolling_back: bool,
}

#[derive(Debug, Default, Clone)]
pub enum SimpleStage {
    #[default]
    Ready,
    Running {
        total: usize,
        completed: usize,
        current_title: String,
        current_pkg: String,
    },
    Report(SimpleReport),
}

#[derive(Debug, Clone)]
pub struct StepOutcome {
    pub item: QueueItem,
    pub new_state: Option<PackageState>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Simple {
    pub stage: SimpleStage,
    selected_categories: [bool; 3],
    excluded_packages: HashSet<String>,
    expanded_category: Option<LiteCategory>,
    pending_queue: Vec<QueueItem>,
    report_succeeded: Vec<ReportItem>,
    report_failed: Vec<(String, String)>,
    backup_done_for_run: bool,
    show_report_details: bool,
}

impl Default for Simple {
    fn default() -> Self {
        Self {
            stage: SimpleStage::Ready,
            selected_categories: [true, true, true],
            excluded_packages: HashSet::new(),
            expanded_category: None,
            pending_queue: Vec::new(),
            report_succeeded: Vec::new(),
            report_failed: Vec::new(),
            backup_done_for_run: false,
            show_report_details: true,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    ToggleCategory(LiteCategory, bool),
    TogglePackage(String, LiteCategory, bool),
    ToggleExpandCategory(LiteCategory),
    StartCleanup,
    BackupFinished { backup_ok: bool },
    StepFinished(StepOutcome),
    ToggleReportDetails,
    RollbackReport,
    RollbackFinished(Vec<(usize, usize, PackageState)>),
    ResetToScan,
    SwitchToPro,
}

const fn cat_index(cat: LiteCategory) -> usize {
    match cat {
        LiteCategory::AdsTrackers => 0,
        LiteCategory::PromoBloat => 1,
        LiteCategory::BackgroundAi => 2,
    }
}

const fn cat_color(cat: LiteCategory) -> Color {
    match cat {
        LiteCategory::AdsTrackers => Color::from_rgb8(0xF5, 0x9E, 0x0B),
        LiteCategory::PromoBloat => Color::from_rgb8(0x10, 0xB9, 0x81),
        LiteCategory::BackgroundAi => Color::from_rgb8(0x81, 0x8C, 0xF8),
    }
}

fn summarize_adb_error(err: &AdbError) -> String {
    let raw = match err {
        AdbError::Generic(s) => s.as_str(),
    };
    let clean = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("at "))
        .take(2)
        .collect::<Vec<_>>()
        .join(" ");
    if clean.chars().count() > 160 {
        let cut: String = clean.chars().take(157).collect();
        format!("{cut}...")
    } else if clean.is_empty() {
        format!("{err:?}")
    } else {
        clean
    }
}

fn run_single_package_action(
    core_pkg: &CorePackage,
    target_state: PackageState,
    user: User,
    device: &Phone,
) -> Result<PackageState, String> {
    let cmds = apply_pkg_state_commands(core_pkg, target_state, user, device);
    if cmds.is_empty() {
        return Err("No ADB command available for this package".to_string());
    }

    // Only the first command mutates package state; secondary commands (`am force-stop`, `pm clear`)
    // are best-effort and may throw `SecurityException: CLEAR_APP_USER_DATA` on OEM ROMs.
    let primary_err = run_adb_shell_action(device.adb_id.clone(), &cmds[0])
        .err()
        .map(|e| summarize_adb_error(&e));

    for cmd in cmds.iter().skip(1) {
        let _ = run_adb_shell_action(device.adb_id.clone(), cmd);
    }

    let fallback_state = if target_state == PackageState::Uninstalled {
        PackageState::Uninstalled
    } else {
        core_pkg.state
    };
    let actual = verify_package_state(&core_pkg.name, &device.adb_id, Some(user.id))
        .unwrap_or(fallback_state);

    if actual == target_state
        || (target_state == PackageState::Disabled
            && matches!(actual, PackageState::Disabled | PackageState::Uninstalled))
    {
        return Ok(actual);
    }

    match attempt_fallback(core_pkg, target_state, actual, user, device) {
        Ok(_) => {
            let after_fallback =
                verify_package_state(&core_pkg.name, &device.adb_id, Some(user.id))
                    .unwrap_or(PackageState::Uninstalled);
            if after_fallback != PackageState::Enabled || target_state == PackageState::Enabled {
                Ok(after_fallback)
            } else {
                Err(primary_err
                    .unwrap_or_else(|| "Package remained enabled after fallback".to_string()))
            }
        }
        Err(fb_err) => Err(primary_err.unwrap_or(fb_err)),
    }
}

impl Simple {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(
        &mut self,
        apps_view: &mut AppsView,
        settings: &Settings,
        device: &Phone,
        msg: Message,
    ) -> Task<Message> {
        match msg {
            Message::ToggleCategory(cat, checked) => {
                self.selected_categories[cat_index(cat)] = checked;
                let i_user = apps_view.selected_user.unwrap_or_default().index;
                if let Some(user_pkgs) = apps_view.phone_packages.get(i_user) {
                    for pkg in user_pkgs {
                        if classify_lite_package(&pkg.name, pkg.removal) == Some(cat) {
                            self.excluded_packages.remove(&pkg.name);
                        }
                    }
                }
                Task::none()
            }
            Message::TogglePackage(pkg_name, cat, checked) => {
                let idx = cat_index(cat);
                let i_user = apps_view.selected_user.unwrap_or_default().index;
                let cat_pkg_names: Vec<String> = apps_view
                    .phone_packages
                    .get(i_user)
                    .map_or(&[][..], Vec::as_slice)
                    .iter()
                    .filter(|p| {
                        p.state == PackageState::Enabled
                            && classify_lite_package(&p.name, p.removal) == Some(cat)
                    })
                    .map(|p| p.name.clone())
                    .collect();

                if checked {
                    if !self.selected_categories[idx] {
                        // Category was unchecked: turn it on and exclude all other packages in this category
                        self.selected_categories[idx] = true;
                        for other in &cat_pkg_names {
                            if other != &pkg_name {
                                self.excluded_packages.insert(other.clone());
                            }
                        }
                    }
                    self.excluded_packages.remove(&pkg_name);
                } else {
                    self.excluded_packages.insert(pkg_name);
                    if !cat_pkg_names.is_empty()
                        && cat_pkg_names
                            .iter()
                            .all(|n| self.excluded_packages.contains(n))
                    {
                        self.selected_categories[idx] = false;
                        for n in &cat_pkg_names {
                            self.excluded_packages.remove(n);
                        }
                    }
                }
                Task::none()
            }
            Message::ToggleExpandCategory(cat) => {
                self.expanded_category = if self.expanded_category == Some(cat) {
                    None
                } else {
                    Some(cat)
                };
                Task::none()
            }
            Message::StartCleanup => self.on_start_cleanup(apps_view, settings, device),
            Message::BackupFinished { backup_ok } => {
                self.backup_done_for_run = backup_ok;
                self.dispatch_next_step(apps_view, device)
            }
            Message::StepFinished(outcome) => self.on_step_finished(apps_view, device, outcome),
            Message::ToggleReportDetails => {
                self.show_report_details = !self.show_report_details;
                Task::none()
            }
            Message::RollbackReport => self.on_rollback_report(apps_view, device),
            Message::RollbackFinished(restored) => {
                for (i_user, pkg_idx, state) in restored {
                    if let Some(pkg) = apps_view
                        .phone_packages
                        .get_mut(i_user)
                        .and_then(|pkgs| pkgs.get_mut(pkg_idx))
                    {
                        pkg.state = state;
                    }
                }
                apps_view.refresh_after_external_change();
                if let SimpleStage::Report(ref mut report) = self.stage {
                    report.is_rolling_back = false;
                    report.rolled_back = true;
                }
                Task::none()
            }
            Message::ResetToScan => {
                self.stage = SimpleStage::Ready;
                Task::none()
            }
            Message::SwitchToPro => Task::none(),
        }
    }

    fn on_start_cleanup(
        &mut self,
        apps_view: &AppsView,
        settings: &Settings,
        device: &Phone,
    ) -> Task<Message> {
        let user = apps_view.selected_user.unwrap_or_default();
        let i_user = user.index;
        let Some(user_pkgs) = apps_view.phone_packages.get(i_user) else {
            return Task::none();
        };

        let prefer_disable = settings.device.disable_mode || supports_disabling(device);
        let lang = settings.lang;
        let mut queue = Vec::new();

        for (pkg_index, pkg) in user_pkgs.iter().enumerate() {
            if pkg.state != PackageState::Enabled {
                continue;
            }
            let Some(cat) = classify_lite_package(&pkg.name, pkg.removal) else {
                continue;
            };
            if !self.selected_categories[cat_index(cat)]
                || self.excluded_packages.contains(&pkg.name)
            {
                continue;
            }
            let parsed = parse_package_description(
                &pkg.name,
                pkg.active_description(lang),
                pkg.removal,
                lang,
            );
            queue.push(QueueItem {
                i_user,
                pkg_index,
                name: pkg.name.clone(),
                title: parsed.title,
                category: cat,
                target_state: pkg.state.opposite(prefer_disable),
            });
        }

        if queue.is_empty() {
            return Task::none();
        }

        self.pending_queue = queue;
        self.report_succeeded.clear();
        self.report_failed.clear();
        self.backup_done_for_run = false;
        self.show_report_details = true;

        let total = self.pending_queue.len();
        let first = &self.pending_queue[0];
        self.stage = SimpleStage::Running {
            total,
            completed: 0,
            current_title: first.title.clone(),
            current_pkg: first.name.clone(),
        };

        // Always snapshot phone state before running batch disable
        let users = device.user_list.clone();
        let device_id = device.adb_id.clone();
        let core_packages: Vec<Vec<CorePackage>> = apps_view
            .phone_packages
            .iter()
            .map(|pkgs| pkgs.iter().map(CorePackage::from).collect())
            .collect();

        Task::perform(
            async move {
                let backup_ok = backup_phone(users, device_id, &core_packages).unwrap_or(false);
                Message::BackupFinished { backup_ok }
            },
            |m| m,
        )
    }

    fn dispatch_next_step(&mut self, apps_view: &AppsView, device: &Phone) -> Task<Message> {
        if self.pending_queue.is_empty() {
            self.stage = SimpleStage::Report(SimpleReport {
                succeeded: std::mem::take(&mut self.report_succeeded),
                failed: std::mem::take(&mut self.report_failed),
                backup_created: self.backup_done_for_run,
                rolled_back: false,
                is_rolling_back: false,
            });
            return Task::none();
        }

        let item = self.pending_queue.remove(0);
        if let SimpleStage::Running {
            ref mut current_title,
            ref mut current_pkg,
            ..
        } = self.stage
        {
            current_title.clone_from(&item.title);
            current_pkg.clone_from(&item.name);
        }

        let Some(pkg_row) = apps_view
            .phone_packages
            .get(item.i_user)
            .and_then(|pkgs| pkgs.get(item.pkg_index))
        else {
            return self.dispatch_next_step(apps_view, device);
        };

        let core_pkg = CorePackage::from(pkg_row);
        let user = apps_view.selected_user.unwrap_or_default();
        let phone = device.clone();

        Task::perform(
            async move {
                match run_single_package_action(&core_pkg, item.target_state, user, &phone) {
                    Ok(actual_state) => StepOutcome {
                        item,
                        new_state: Some(actual_state),
                        error: None,
                    },
                    Err(err) => StepOutcome {
                        item,
                        new_state: None,
                        error: Some(err),
                    },
                }
            },
            Message::StepFinished,
        )
    }

    fn on_step_finished(
        &mut self,
        apps_view: &mut AppsView,
        device: &Phone,
        outcome: StepOutcome,
    ) -> Task<Message> {
        if let SimpleStage::Running {
            ref mut completed, ..
        } = self.stage
        {
            *completed += 1;
        }

        if let Some(new_state) = outcome.new_state {
            if let Some(pkg) = apps_view
                .phone_packages
                .get_mut(outcome.item.i_user)
                .and_then(|pkgs| pkgs.get_mut(outcome.item.pkg_index))
            {
                pkg.state = new_state;
                pkg.selected = false;
            }
            apps_view.refresh_after_external_change();
            self.report_succeeded.push(ReportItem {
                i_user: outcome.item.i_user,
                pkg_index: outcome.item.pkg_index,
                name: outcome.item.name,
                title: outcome.item.title,
                category: outcome.item.category,
                new_state,
            });
        } else {
            self.report_failed.push((
                outcome.item.title,
                outcome
                    .error
                    .unwrap_or_else(|| "Unknown ADB error".to_string()),
            ));
        }

        self.dispatch_next_step(apps_view, device)
    }

    fn on_rollback_report(&mut self, apps_view: &AppsView, device: &Phone) -> Task<Message> {
        let items: Vec<ReportItem> = match &mut self.stage {
            SimpleStage::Report(report) if !report.is_rolling_back && !report.rolled_back => {
                report.is_rolling_back = true;
                report.succeeded.clone()
            }
            _ => return Task::none(),
        };

        let user = apps_view.selected_user.unwrap_or_default();
        let phone = device.clone();
        let mut packages_snapshot = Vec::with_capacity(items.len());
        for item in items {
            if let Some(row_pkg) = apps_view
                .phone_packages
                .get(item.i_user)
                .and_then(|pkgs| pkgs.get(item.pkg_index))
            {
                packages_snapshot.push((item.i_user, item.pkg_index, CorePackage::from(row_pkg)));
            }
        }

        Task::perform(
            async move {
                let mut restored = Vec::new();
                for (i_user, pkg_index, core_pkg) in packages_snapshot {
                    if let Ok(actual) =
                        run_single_package_action(&core_pkg, PackageState::Enabled, user, &phone)
                    {
                        restored.push((i_user, pkg_index, actual));
                    }
                }
                restored
            },
            Message::RollbackFinished,
        )
    }

    #[must_use]
    pub fn view<'a>(
        &'a self,
        apps_view: &'a AppsView,
        settings: &Settings,
        device: &Phone,
    ) -> Element<'a, Message, Theme, Renderer> {
        let lang = settings.lang;
        match &self.stage {
            SimpleStage::Ready => self.ready_view(apps_view, settings, device, lang),
            SimpleStage::Running {
                total,
                completed,
                current_title,
                current_pkg,
            } => Self::running_view(*total, *completed, current_title, current_pkg, lang),
            SimpleStage::Report(report) => self.report_view(report, lang),
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Simple mode dashboard builds 3 category cards cleanly"
    )]
    fn ready_view<'a>(
        &'a self,
        apps_view: &'a AppsView,
        settings: &Settings,
        device: &Phone,
        lang: Lang,
    ) -> Element<'a, Message, Theme, Renderer> {
        let i_user = apps_view.selected_user.unwrap_or_default().index;
        let user_pkgs = apps_view
            .phone_packages
            .get(i_user)
            .map_or(&[][..], Vec::as_slice);

        let mut active_by_cat: [Vec<&PackageRow>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut disabled_count = 0usize;

        for pkg in user_pkgs {
            let Some(cat) = classify_lite_package(&pkg.name, pkg.removal) else {
                continue;
            };
            if pkg.state == PackageState::Enabled {
                active_by_cat[cat_index(cat)].push(pkg);
            } else {
                disabled_count += 1;
            }
        }

        let is_pkg_selected = |pkg_name: &str, cat: LiteCategory| -> bool {
            self.selected_categories[cat_index(cat)] && !self.excluded_packages.contains(pkg_name)
        };
        let total_active: usize = active_by_cat.iter().map(Vec::len).sum();
        let selected_active: usize = LiteCategory::ALL
            .iter()
            .map(|&c| {
                active_by_cat[cat_index(c)]
                    .iter()
                    .filter(|p| is_pkg_selected(&p.name, c))
                    .count()
            })
            .sum();

        let header = column![
            row![
                container(text(lang.pick("ОБЫЧНЫЙ РЕЖИМ", "SIMPLE MODE")).size(11)).padding([3, 10]).style(
                    style::Container::Badge(Color::from_rgb8(0x34, 0xD3, 0x99), 0.16)
                ),
                text(format!("{} — {}", device.model, lang.pick("быстрая безопасная очистка", "quick safe cleanup")))
                    .size(13)
                    .style(style::Text::Commentary),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            text(lang.pick(
                "Отключение рекламы, телеметрии и лишнего фонового софта",
                "Disable Ads, Telemetry & Unwanted Background Services",
            ))
            .size(24),
            text(lang.pick(
                "Подобран только самый безопасный список. Звонки, мессенджеры, камера, банковские приложения и шрифты не затрагиваются.",
                "Only the safest curated list is selected. Calls, messaging, camera, banking apps, and system fonts are untouched.",
            ))
            .size(14)
            .style(style::Text::Commentary),
        ]
        .spacing(6);

        let battery_banner: Element<'a, Message, Theme, Renderer> = if let Some(level) =
            device.battery_level.filter(|&b| b < 20)
        {
            container(
                    text(match lang {
                        Lang::Ru => format!(
                            "⚠️ Низкий заряд батареи ({level}%). Желательно подключить кабель перед очисткой."
                        ),
                        Lang::En => format!(
                            "⚠️ Low battery ({level}%). Consider charging before running cleanup."
                        ),
                    })
                    .size(13),
                )
                .padding([8, 12])
                .width(Length::Fill)
                .style(style::Container::WarningBanner)
                .into()
        } else {
            Space::new().height(0).into()
        };

        let mut cards_col = column![].spacing(12).width(Length::Fill);
        for cat in LiteCategory::ALL {
            let idx = cat_index(cat);
            let items = &active_by_cat[idx];
            let accent = cat_color(cat);
            let checked = self.selected_categories[idx];
            let selected_in_cat = items
                .iter()
                .filter(|p| is_pkg_selected(&p.name, cat))
                .count();
            let is_expanded = self.expanded_category == Some(cat);

            let cat_checkbox = checkbox(checked)
                .label(lite_category_title(cat, lang))
                .on_toggle(move |v| Message::ToggleCategory(cat, v))
                .size(20)
                .style(style::CheckBox::SettingsEnabled);

            let count_badge = container(
                text(match lang {
                    Lang::Ru => {
                        if selected_in_cat == items.len() {
                            format!("Активных: {}", items.len())
                        } else {
                            format!("Выбрано: {selected_in_cat} из {}", items.len())
                        }
                    }
                    Lang::En => {
                        if selected_in_cat == items.len() {
                            format!("Active: {}", items.len())
                        } else {
                            format!("Selected: {selected_in_cat} of {}", items.len())
                        }
                    }
                })
                .size(12),
            )
            .padding([3, 10])
            .style(style::Container::Badge(accent, 0.14));

            let expand_btn: Element<'a, Message, Theme, Renderer> = if items.is_empty() {
                Space::new().width(0).into()
            } else {
                button(
                    text(if is_expanded {
                        lang.pick("Свернуть список ▲", "Collapse list ▲")
                    } else {
                        lang.pick("Редактировать список ▼", "Edit list ▼")
                    })
                    .size(12),
                )
                .padding([4, 10])
                .style(style::Button::Pill(is_expanded))
                .on_press(Message::ToggleExpandCategory(cat))
                .into()
            };

            let mut card_content = column![
                row![
                    cat_checkbox,
                    Space::new().width(Length::Fill),
                    count_badge,
                    expand_btn,
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(lite_category_desc(cat, lang))
                    .size(13)
                    .style(style::Text::Commentary),
            ]
            .spacing(8);

            if is_expanded && !items.is_empty() {
                let list_col = items.iter().fold(column![].spacing(6), |acc, pkg| {
                    let parsed = parse_package_description(
                        &pkg.name,
                        pkg.active_description(lang),
                        pkg.removal,
                        lang,
                    );
                    let pkg_checked = is_pkg_selected(&pkg.name, cat);
                    let pkg_name_owned = pkg.name.clone();
                    let pkg_cb = checkbox(pkg_checked)
                        .label(parsed.title)
                        .on_toggle(move |v| Message::TogglePackage(pkg_name_owned.clone(), cat, v))
                        .size(17)
                        .style(style::CheckBox::PackageEnabled);
                    acc.push(
                        row![
                            pkg_cb,
                            text(&pkg.name)
                                .size(12)
                                .style(style::Text::Color(Color::from_rgb8(0x81, 0x8C, 0xF8))),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                });
                card_content = card_content.push(
                    container(list_col)
                        .padding(10)
                        .width(Length::Fill)
                        .style(style::Container::Background),
                );
            }

            cards_col = cards_col.push(
                container(card_content)
                    .padding(16)
                    .width(Length::Fill)
                    .style(style::Container::Frame),
            );
        }

        let action_box: Element<'a, Message, Theme, Renderer> = if total_active == 0 {
            container(
                row![
                    column![
                        text(lang.pick(
                            "Смартфон уже очищен!",
                            "Your phone is already clean!",
                        ))
                        .size(18)
                        .style(style::Text::Ok),
                        text(match lang {
                            Lang::Ru => format!(
                                "Все {disabled_count} известных рекламных и телеметрических служб из лайтового профиля уже отключены."
                            ),
                            Lang::En => format!(
                                "All {disabled_count} known ad & telemetry services in the lite profile are already disabled."
                            ),
                        })
                        .size(13)
                        .style(style::Text::Commentary),
                    ]
                    .spacing(4),
                    Space::new().width(Length::Fill),
                    button(text(lang.pick("Открыть PRO-режим →", "Open PRO Mode →")).size(14))
                        .padding([10, 18])
                        .style(style::Button::Primary)
                        .on_press(Message::SwitchToPro),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding(18)
            .width(Length::Fill)
            .style(style::Container::BorderedFrame)
            .into()
        } else {
            let disable_note = if settings.device.disable_mode || supports_disabling(device) {
                lang.pick(
                    "Режим безопасного отключения + автоматический бэкап перед стартом",
                    "Safe Disable mode + automatic backup snapshot before starting",
                )
            } else {
                lang.pick(
                    "Удаление для текущего пользователя + автоматический бэкап",
                    "User-0 uninstall + automatic backup snapshot",
                )
            };

            let mut main_btn = button(
                text(match lang {
                    Lang::Ru => format!("Безопасно отключить ({selected_active})"),
                    Lang::En => format!("Safely disable ({selected_active})"),
                })
                .size(15),
            )
            .padding([12, 22])
            .style(style::Button::SafeAction);

            if selected_active > 0 {
                main_btn = main_btn.on_press(Message::StartCleanup);
            }

            container(
                row![
                    column![
                        text(lang.pick("Всё готово к очистке", "Ready to clean up")).size(16),
                        text(disable_note).size(13).style(style::Text::Commentary),
                    ]
                    .spacing(4),
                    Space::new().width(Length::Fill),
                    button(text(lang.pick("PRO-режим", "PRO Mode")).size(14))
                        .padding([10, 14])
                        .style(style::Button::Pill(false))
                        .on_press(Message::SwitchToPro),
                    main_btn,
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding(18)
            .width(Length::Fill)
            .style(style::Container::BorderedFrame)
            .into()
        };

        let body = column![battery_banner, header, cards_col, action_box]
            .spacing(16)
            .max_width(880)
            .width(Length::Fill);

        container(scrollable(
            container(body)
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding(20),
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    #[allow(
        clippy::cast_precision_loss,
        reason = "UI package counts are under a few hundred"
    )]
    fn running_view<'a>(
        total: usize,
        completed: usize,
        current_title: &'a str,
        current_pkg: &'a str,
        lang: Lang,
    ) -> Element<'a, Message, Theme, Renderer> {
        let ratio = if total == 0 {
            0.0
        } else {
            completed as f32 / total as f32
        };

        let card = container(
            column![
                text(lang.pick(
                    "Выполняется безопасное отключение...",
                    "Safely disabling services..."
                ))
                .size(22),
                text(match lang {
                    Lang::Ru => format!("Обработано: {completed} из {total}"),
                    Lang::En => format!("Processed: {completed} of {total}"),
                })
                .size(15)
                .style(style::Text::Commentary),
                progress_bar(0.0..=1.0, ratio).length(Length::Fill),
                container(
                    column![
                        text(current_title).size(15),
                        text(current_pkg)
                            .size(12)
                            .style(style::Text::Color(Color::from_rgb8(0x81, 0x8C, 0xF8))),
                    ]
                    .spacing(4),
                )
                .padding(12)
                .width(Length::Fill)
                .style(style::Container::Background),
            ]
            .spacing(14),
        )
        .width(640)
        .padding(28)
        .style(style::Container::Frame);

        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(20)
            .into()
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Report view displays summary stats, item list, rollback, and Pro CTA"
    )]
    fn report_view<'a>(
        &self,
        report: &'a SimpleReport,
        lang: Lang,
    ) -> Element<'a, Message, Theme, Renderer> {
        let title_text = if report.rolled_back {
            lang.pick("Изменения отменены", "Changes rolled back")
        } else {
            lang.pick("Отчёт об очистке", "Cleanup Report")
        };

        let summary_subtitle = if report.rolled_back {
            lang.pick(
                "Все отключённые в этом сеансе службы были снова включены.",
                "All services disabled during this session have been re-enabled.",
            )
            .to_string()
        } else {
            match lang {
                Lang::Ru => format!(
                    "Безопасно отключено служб: {}. {}",
                    report.succeeded.len(),
                    if report.backup_created {
                        "Резервная копия состояния сохранена."
                    } else {
                        "Готово."
                    }
                ),
                Lang::En => format!(
                    "Safely disabled {} services. {}",
                    report.succeeded.len(),
                    if report.backup_created {
                        "Backup snapshot saved."
                    } else {
                        "Done."
                    }
                ),
            }
        };

        let mut summary_cards = row![
            container(
                column![
                    text(lang.pick("Отключено служб", "Disabled"))
                        .size(12)
                        .style(style::Text::Commentary),
                    text(report.succeeded.len().to_string())
                        .size(24)
                        .style(style::Text::Color(Color::from_rgb8(0x34, 0xD3, 0x99))),
                ]
                .spacing(2),
            )
            .padding(14)
            .width(Length::FillPortion(1))
            .style(style::Container::Frame),
            container(
                column![
                    text(lang.pick("Пропущено / ошибки", "Skipped / errors"))
                        .size(12)
                        .style(style::Text::Commentary),
                    text(report.failed.len().to_string())
                        .size(24)
                        .style(style::Text::Color(Color::from_rgb8(0xFB, 0xBF, 0x24))),
                ]
                .spacing(2),
            )
            .padding(14)
            .width(Length::FillPortion(1))
            .style(style::Container::Frame),
            container(
                column![
                    text(lang.pick("Резервная копия", "Backup snapshot"))
                        .size(12)
                        .style(style::Text::Commentary),
                    text(if report.backup_created {
                        lang.pick("Сохранена", "Saved")
                    } else {
                        lang.pick("Не создана", "Skipped")
                    })
                    .size(18)
                    .style(style::Text::Color(Color::from_rgb8(0x81, 0x8C, 0xF8))),
                ]
                .spacing(4),
            )
            .padding(14)
            .width(Length::FillPortion(1))
            .style(style::Container::Frame),
        ]
        .spacing(10)
        .width(Length::Fill);

        if report.rolled_back {
            summary_cards = row![
                container(
                    text(lang.pick(
                        "Откат выполнен успешно. Устройство возвращено к состоянию до очистки.",
                        "Rollback completed. Your device is back to its pre-cleanup state.",
                    ))
                    .size(15)
                    .style(style::Text::Ok),
                )
                .padding(16)
                .width(Length::Fill)
                .style(style::Container::Frame)
            ];
        }

        let details_toggle = button(
            text(if self.show_report_details {
                lang.pick("Скрыть детали отчёта ▲", "Hide report details ▲")
            } else {
                lang.pick("Показать что отключено ▼", "Show disabled services ▼")
            })
            .size(13),
        )
        .padding([6, 12])
        .style(style::Button::Pill(self.show_report_details))
        .on_press(Message::ToggleReportDetails);

        let mut rollback_btn = button(
            text(if report.is_rolling_back {
                lang.pick("Возвращаю...", "Rolling back...")
            } else if report.rolled_back {
                lang.pick("Возвращено", "Rolled back")
            } else {
                lang.pick("Вернуть всё как было", "Rollback changes")
            })
            .size(13),
        )
        .padding([6, 14])
        .style(style::Button::Pill(false));

        if !report.rolled_back && !report.is_rolling_back && !report.succeeded.is_empty() {
            rollback_btn = rollback_btn.on_press(Message::RollbackReport);
        }

        let mut report_body = column![
            row![
                column![
                    text(title_text).size(24),
                    text(summary_subtitle)
                        .size(14)
                        .style(style::Text::Commentary),
                ]
                .spacing(4),
                Space::new().width(Length::Fill),
                details_toggle,
                rollback_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            summary_cards,
        ]
        .spacing(14)
        .width(Length::Fill);

        if self.show_report_details && !report.succeeded.is_empty() {
            let items_col = report
                .succeeded
                .iter()
                .fold(column![].spacing(6), |acc, item| {
                    let badge = container(text(lite_category_title(item.category, lang)).size(11))
                        .padding([2, 8])
                        .style(style::Container::Badge(cat_color(item.category), 0.14));
                    acc.push(
                        container(
                            row![
                                text("✓")
                                    .size(14)
                                    .style(style::Text::Color(Color::from_rgb8(0x34, 0xD3, 0x99))),
                                column![
                                    row![text(&item.title).size(14), badge]
                                        .spacing(8)
                                        .align_y(Alignment::Center),
                                    text(&item.name).size(12).style(style::Text::Color(
                                        Color::from_rgb8(0x81, 0x8C, 0xF8)
                                    )),
                                ]
                                .spacing(2),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        )
                        .padding(10)
                        .width(Length::Fill)
                        .style(style::Container::Background),
                    )
                });

            report_body = report_body.push(
                container(items_col)
                    .padding(12)
                    .width(Length::Fill)
                    .style(style::Container::Frame),
            );
        }

        if !report.failed.is_empty() {
            let err_col = report
                .failed
                .iter()
                .fold(column![].spacing(6), |acc, (name, err)| {
                    acc.push(
                        text(format!("• {name}: {err}"))
                            .size(12)
                            .style(style::Text::Danger),
                    )
                });
            report_body = report_body.push(
                container(
                    column![
                        text(lang.pick(
                            "Не удалось отключить (защищено прошивкой):",
                            "Could not disable (protected by firmware):",
                        ))
                        .size(13),
                        err_col,
                    ]
                    .spacing(6),
                )
                .padding(12)
                .width(Length::Fill)
                .style(style::Container::WarningBanner),
            );
        }

        // Prominent PRO mode invitation card
        let pro_invite = container(
            row![
                column![
                    text(lang.pick(
                        "Нужна более тонкая настройка?",
                        "Want deeper control over your phone?",
                    ))
                    .size(18),
                    text(lang.pick(
                        "Откройте PRO-режим: полный каталог из 480+ служб устройства, фильтры по производителю, поиск и ручное управление каждой карточкой.",
                        "Switch to PRO Mode to inspect all 480+ packages, use manufacturer filters, search, and toggle any package manually.",
                    ))
                    .size(13)
                    .style(style::Text::Commentary),
                ]
                .spacing(4)
                .width(Length::Fill),
                button(text(lang.pick("Заново", "Scan again")).size(14))
                    .padding([10, 14])
                    .style(style::Button::Pill(false))
                    .on_press(Message::ResetToScan),
                button(text(lang.pick("Открыть PRO-режим →", "Open PRO Mode →")).size(14))
                    .padding([10, 20])
                    .style(style::Button::Primary)
                    .on_press(Message::SwitchToPro),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding(18)
        .width(Length::Fill)
        .style(style::Container::BorderedFrame);

        report_body = report_body.push(pro_invite);

        container(scrollable(
            container(report_body.max_width(880))
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding(20),
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}
