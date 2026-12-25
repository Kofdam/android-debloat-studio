use crate::i18n::Lang;
use crate::style;
use crate::theme::Theme;
use crate::widgets::modal::Modal;
use crate::widgets::text;
use iced::widget::{Space, button, column, container, row};
use iced::{Alignment, Color, Element, Length, Renderer, alignment};

const TOTAL_STEPS: usize = 3;

#[derive(Debug, Default, Clone)]
pub struct Onboarding {
    pub is_open: bool,
    pub step: usize,
}

#[derive(Debug, Clone)]
pub enum Message {
    Next,
    Prev,
    GoToStep(usize),
    Complete,
    SetLang(Lang),
}

impl Onboarding {
    #[must_use]
    pub const fn from_completed(completed: bool) -> Self {
        Self {
            is_open: !completed,
            step: 0,
        }
    }

    pub fn open(&mut self) {
        self.step = 0;
        self.is_open = true;
    }

    pub fn update(&mut self, msg: &Message) -> Option<bool> {
        match *msg {
            Message::Next => {
                if self.step + 1 < TOTAL_STEPS {
                    self.step += 1;
                    None
                } else {
                    self.is_open = false;
                    Some(true)
                }
            }
            Message::Prev => {
                self.step = self.step.saturating_sub(1);
                None
            }
            Message::GoToStep(s) => {
                self.step = s.min(TOTAL_STEPS - 1);
                None
            }
            Message::Complete => {
                self.is_open = false;
                Some(true)
            }
            Message::SetLang(_) => None,
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Three onboarding steps with localized UI copy"
    )]
    pub fn overlay<'a>(
        &self,
        underlay: Element<'a, Message, Theme, Renderer>,
        lang: Lang,
    ) -> Element<'a, Message, Theme, Renderer> {
        let step_indicator = (0..TOTAL_STEPS).fold(row![].spacing(6), |acc, idx| {
            let label = format!("{}", idx + 1);
            acc.push(
                button(text(label).size(12).align_x(alignment::Horizontal::Center))
                    .padding([4, 10])
                    .style(style::Button::Pill(self.step == idx))
                    .on_press(Message::GoToStep(idx)),
            )
        });

        let lang_switch = container(
            row![
                button(text("RU").size(12))
                    .padding([4, 8])
                    .style(style::Button::Pill(lang == Lang::Ru))
                    .on_press(Message::SetLang(Lang::Ru)),
                button(text("EN").size(12))
                    .padding([4, 8])
                    .style(style::Button::Pill(lang == Lang::En))
                    .on_press(Message::SetLang(Lang::En)),
            ]
            .spacing(2),
        )
        .padding(2)
        .style(style::Container::Background);

        let top_bar = row![
            text(match lang {
                Lang::Ru => format!("Шаг {} из {TOTAL_STEPS}", self.step + 1),
                Lang::En => format!("Step {} of {TOTAL_STEPS}", self.step + 1),
            })
            .size(13)
            .style(style::Text::Commentary),
            Space::new().width(10),
            step_indicator,
            Space::new().width(Length::Fill),
            lang_switch,
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let (badge_label, title_text, bullets) = match self.step {
            0 => (
                lang.pick("ДОБРО ПОЖАЛОВАТЬ", "WELCOME"),
                lang.pick(
                    "Android Debloat Studio — безопасная очистка смартфона",
                    "Android Debloat Studio — Safe Android Debloating",
                ),
                vec![
                    lang.pick(
                        "• Все службы и системные приложения сгруппированы по уровню риска: «Безопасно», «С осторожностью» и «Опасно».",
                        "• Every package is categorized by safety level: Safe (Recommended), Caution, and System / Unsafe.",
                    ),
                    lang.pick(
                        "• В карточке каждого пакета указано понятное описание и блок «💡» с последствиями отключения.",
                        "• Each card shows a clear explanation and a '💡' hint describing the impact of disabling it.",
                    ),
                    lang.pick(
                        "• По умолчанию используется режим отключения (Disable): приложение не удаляется навсегда и легко включается обратно.",
                        "• Disable mode is preferred when supported: packages can be re-enabled anytime without data loss.",
                    ),
                ],
            ),
            1 => (
                lang.pick("ПОДКЛЮЧЕНИЕ", "DEVICE SETUP"),
                lang.pick(
                    "Как подключить Android-смартфон по ADB",
                    "How to Connect Your Phone via ADB",
                ),
                vec![
                    lang.pick(
                        "1. На телефоне: Настройки → О телефоне → нажмите 7 раз на «Номер сборки», чтобы открыть режим разработчика.",
                        "1. On your phone: Settings → About phone → tap Build number 7 times to enable Developer options.",
                    ),
                    lang.pick(
                        "2. Откройте «Для разработчиков» и включите «Отладка по USB» (или «Беспроводная отладка» по Wi-Fi).",
                        "2. Open Developer options and turn on USB Debugging (or Wireless debugging over Wi-Fi).",
                    ),
                    lang.pick(
                        "3. Подключите кабель (режим «Передача файлов») и нажмите «Разрешить отладку» во всплывающем окне телефона.",
                        "3. Plug in USB (File Transfer mode) and accept the 'Allow USB debugging' dialog on your phone.",
                    ),
                    lang.pick(
                        "Windows: если телефон не виден по кабелю, установите USB-драйвер производителя или подключитесь по Wi-Fi ADB.",
                        "Windows tip: if USB detection fails, install your OEM USB driver or connect via Wireless ADB.",
                    ),
                ],
            ),
            _ => (
                lang.pick("ФИЛЬТРЫ И БЭКАПЫ", "FILTERS & BACKUPS"),
                lang.pick(
                    "Быстрая работа без лишнего шума",
                    "Smart Filtering & One-Click Backups",
                ),
                vec![
                    lang.pick(
                        "• Выберите нужный фильтр и нажмите «Выбрать всё» под фильтрами для быстрой подготовки списка.",
                        "• Pick any filter and click 'Select all' below the filters to stage packages quickly.",
                    ),
                    lang.pick(
                        "• Галочка «Не отображать отключённые сервисы» скрывает уже выключенные службы. Нажмите «Отключено сейчас», чтобы вернуть их в список.",
                        "• 'Hide disabled services' keeps already-disabled apps out of the way. Click 'Disabled now' to inspect or restore them.",
                    ),
                    lang.pick(
                        "• Перед массовыми изменениями зайдите в «Настройки → Создать бэкап» — снимок состояния позволит откатиться в 1 клик.",
                        "• Create a snapshot in Settings → Backup before bulk changes so you can roll back anytime.",
                    ),
                ],
            ),
        };

        let badge = container(text(badge_label).size(11))
            .padding([3, 10])
            .style(style::Container::Badge(
                Color::from_rgb8(0x81, 0x8C, 0xF8),
                0.16,
            ));

        let bullet_col = bullets
            .into_iter()
            .fold(column![].spacing(10), |col, line| {
                col.push(text(line).size(14))
            });

        let body_box = container(bullet_col)
            .padding(16)
            .width(Length::Fill)
            .style(style::Container::Frame);

        let prev_btn: Element<'a, Message, Theme, Renderer> = if self.step > 0 {
            button(text(lang.pick("← Назад", "← Back")).size(14))
                .padding([8, 16])
                .style(style::Button::Pill(false))
                .on_press(Message::Prev)
                .into()
        } else {
            Space::new().width(0).into()
        };

        let next_label = if self.step + 1 < TOTAL_STEPS {
            lang.pick("Далее →", "Next →")
        } else {
            lang.pick("Начать работу", "Get Started")
        };

        let footer = row![
            button(text(lang.pick("Пропустить", "Skip")).size(14))
                .padding([8, 14])
                .style(style::Button::Pill(false))
                .on_press(Message::Complete),
            Space::new().width(Length::Fill),
            prev_btn,
            button(text(next_label).size(14))
                .padding([8, 18])
                .style(style::Button::Primary)
                .on_press(Message::Next),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let modal_card = container(
            column![top_bar, badge, text(title_text).size(22), body_box, footer,]
                .spacing(14)
                .align_x(Alignment::Start),
        )
        .width(680)
        .padding(24)
        .style(style::Container::Background);

        Modal::new(underlay, modal_card)
            .on_blur(Message::Complete)
            .into()
    }
}
