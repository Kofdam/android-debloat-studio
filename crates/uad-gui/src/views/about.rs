use crate::helpers::button_primary;
use crate::i18n::Lang;
use crate::theme::Theme;
use crate::{gui::UpdateState, style, widgets::text};
use iced::widget::{Space, column, container, row};
use iced::{Alignment, Element, Length, Renderer};
use log::error;
use std::path::PathBuf;
use uad_core::CACHE_DIR;
use uad_core::adb;
use uad_core::uad_lists::LIST_FNAME;
#[cfg(feature = "self-update")]
use uad_core::update::SelfUpdateStatus;
#[cfg(feature = "self-update")]
use uad_core::utils::NAME;
use uad_core::utils::{FORK_GITHUB_REPO, FULL_NAME, last_modified_date, open_url};

#[derive(Default, Debug, Clone)]
pub struct About {}

#[derive(Debug, Clone)]
pub enum Message {
    UrlPressed(PathBuf),
    UpdateUadLists,
    DoSelfUpdate,
}

impl About {
    #[allow(
        clippy::unused_self,
        clippy::too_many_lines,
        reason = "Trait-like view method; bilingual layout builders inline"
    )]
    pub fn update(&mut self, msg: Message) {
        if let Message::UrlPressed(url) = msg {
            open_url(url);
        }
    }

    #[allow(
        clippy::unused_self,
        clippy::too_many_lines,
        reason = "Trait-like view method; bilingual layout builders inline"
    )]
    pub fn view(
        &self,
        update_state: &UpdateState,
        lang: Lang,
    ) -> Element<'_, Message, Theme, Renderer> {
        let about_text = text(format!(
            "{FULL_NAME} — {}",
            lang.pick(
                "свободное приложение с открытым исходным кодом для удобного и безопасного отключения предустановленных программ на Android.",
                "a free and open-source desktop application for safely disabling and managing pre-installed Android apps.",
            )
        ));

        let descr_container = container(about_text)
            .width(Length::Fill)
            .padding(25)
            .style(style::Container::Frame);

        let date = last_modified_date(CACHE_DIR.join(LIST_FNAME));
        let uad_list_text = text(format!(
            "{}: v{}",
            lang.pick("База пакетов", "Package list"),
            date.format("%Y%m%d")
        ))
        .width(290);
        let last_update_text = text(update_state.uad_list.to_string());
        let uad_lists_btn =
            button_primary(lang.pick("Обновить", "Update")).on_press(Message::UpdateUadLists);

        #[cfg(feature = "self-update")]
        let self_update_row = {
            let self_update_btn =
                button_primary(lang.pick("Обновить", "Update")).on_press(Message::DoSelfUpdate);

            let uad_version_text = text(format!(
                "{} {NAME}: v{}",
                lang.pick("Версия", "Version"),
                env!("CARGO_PKG_VERSION")
            ))
            .width(290);

            let self_update_text = update_state
                .self_update
                .latest_release
                .as_ref()
                .map_or_else(
                    || {
                        if update_state.self_update.status == SelfUpdateStatus::Done {
                            lang.pick("(Обновлений нет)", "(No update available)")
                                .to_string()
                        } else {
                            update_state.self_update.status.to_string()
                        }
                    },
                    |r| {
                        if update_state.self_update.status == SelfUpdateStatus::Updating {
                            update_state.self_update.status.to_string()
                        } else {
                            format!(
                                "({} {})",
                                lang.pick("Доступна версия", "Available:"),
                                r.tag_name
                            )
                        }
                    },
                );

            let last_self_update_text = text(self_update_text).style(style::Text::Default);

            row![uad_version_text, self_update_btn, last_self_update_text]
                .align_y(Alignment::Center)
                .spacing(10)
                .width(680)
        };

        let uad_list_row = row![uad_list_text, uad_lists_btn, last_update_text]
            .align_y(Alignment::Center)
            .spacing(10)
            .width(680);

        let adb_version_text = text(match adb::ACommand::new().version() {
            Ok(s) => s
                .lines()
                .next()
                .unwrap_or_else(|| unreachable!())
                .to_string(),
            Err(e) => {
                error!("{e}");
                lang.pick(
                    "Не удалось получить версию ADB. Проверьте, установлен ли ADB.",
                    "Couldn't fetch ADB version. Is ADB installed?",
                )
                .into()
            }
        })
        .width(Length::Fill);
        let adb_version_row = row![adb_version_text].align_y(Alignment::Center).width(680);

        #[cfg(feature = "self-update")]
        let update_column = column![uad_list_row, self_update_row, adb_version_row];
        #[cfg(not(feature = "self-update"))]
        let update_column = column![uad_list_row, adb_version_row];

        let update_column = update_column.align_x(Alignment::Center).spacing(10);

        let update_container = container(update_column)
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding(10)
            .style(style::Container::Frame);

        let log_btn = button_primary(lang.pick("Открыть папку логов", "Open log directory"))
            .on_press(Message::UrlPressed(CACHE_DIR.to_path_buf()));

        let mut action_buttons = vec![log_btn.into()];
        if let Some(repo_slug) = FORK_GITHUB_REPO {
            action_buttons.insert(
                0,
                button_primary("GitHub")
                    .on_press(Message::UrlPressed(PathBuf::from(format!(
                        "https://github.com/{repo_slug}"
                    ))))
                    .into(),
            );
            action_buttons.insert(
                1,
                button_primary(lang.pick("Сообщить об ошибке", "Report issue"))
                    .on_press(Message::UrlPressed(PathBuf::from(format!(
                        "https://github.com/{repo_slug}/issues"
                    ))))
                    .into(),
            );
        }
        let row = row(action_buttons).spacing(12);

        let credits_row = row![
            text(lang.pick(
                "Благодарности: создано на базе открытого проекта Universal Android Debloater Next Generation (@0x192 и UAD Alliance).",
                "Credits: built upon the open-source Universal Android Debloater Next Generation project (@0x192 & UAD Alliance).",
            ))
            .size(12)
            .style(style::Text::Commentary),
        ];

        let content = column![
            Space::new().width(Length::Fill).height(Length::Shrink),
            descr_container,
            update_container,
            row,
            credits_row,
        ]
        .width(Length::Fill)
        .spacing(20)
        .align_x(Alignment::Center);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(10)
            .into()
    }
}
