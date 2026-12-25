use uad_core::uad_lists::{LiteCategory, PackageState, Removal, UadList};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Ru,
    En,
}

impl Lang {
    #[must_use]
    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("en") {
            Self::En
        } else {
            Self::Ru
        }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ru => "Русский",
            Self::En => "English",
        }
    }

    #[must_use]
    pub const fn pick(self, ru: &'static str, en: &'static str) -> &'static str {
        match self {
            Self::Ru => ru,
            Self::En => en,
        }
    }
}

#[must_use]
pub const fn removal_label(removal: Removal, lang: Lang) -> &'static str {
    match (removal, lang) {
        (Removal::All, Lang::Ru) => "Все категории",
        (Removal::All, Lang::En) => "All removals",
        (Removal::Recommended, Lang::Ru) => "Безопасно",
        (Removal::Recommended, Lang::En) => "Recommended",
        (Removal::Advanced, Lang::Ru) => "С осторожностью",
        (Removal::Advanced, Lang::En) => "Advanced",
        (Removal::Expert, Lang::Ru) => "Эксперт",
        (Removal::Expert, Lang::En) => "Expert",
        (Removal::Unsafe, Lang::Ru) => "Опасно",
        (Removal::Unsafe, Lang::En) => "Unsafe",
        (Removal::Unlisted, Lang::Ru) => "Не протестировано",
        (Removal::Unlisted, Lang::En) => "Untested",
    }
}

#[must_use]
pub const fn state_label(state: PackageState, lang: Lang) -> &'static str {
    match (state, lang) {
        (PackageState::All, Lang::Ru) => "Все статусы",
        (PackageState::All, Lang::En) => "All states",
        (PackageState::Enabled, Lang::Ru) => "Активен",
        (PackageState::Enabled, Lang::En) => "Enabled",
        (PackageState::Disabled, Lang::Ru) => "Отключён",
        (PackageState::Disabled, Lang::En) => "Disabled",
        (PackageState::Uninstalled, Lang::Ru) => "Удалён",
        (PackageState::Uninstalled, Lang::En) => "Uninstalled",
    }
}

#[must_use]
pub const fn list_label(list: UadList, lang: Lang) -> &'static str {
    match (list, lang) {
        (UadList::All, Lang::Ru) => "Все списки",
        (UadList::All, Lang::En) => "All lists",
        (UadList::Aosp, _) => "AOSP",
        (UadList::Carrier, Lang::Ru) => "Оператор",
        (UadList::Carrier, Lang::En) => "Carrier",
        (UadList::Google, _) => "Google",
        (UadList::Misc, Lang::Ru) => "Разное",
        (UadList::Misc, Lang::En) => "Misc",
        (UadList::Oem, _) => "OEM",
        (UadList::Pending, Lang::Ru) => "На проверке",
        (UadList::Pending, Lang::En) => "Pending",
        (UadList::Unlisted, Lang::Ru) => "Не протестировано",
        (UadList::Unlisted, Lang::En) => "Untested",
    }
}

/// Detect human-readable vendor/category badge from package ID and list type.
#[must_use]
pub fn detect_vendor(pkg_id: &str, list: UadList, lang: Lang) -> &'static str {
    let p = pkg_id.to_lowercase();
    if [
        "samsung",
        "sec.",
        "knox",
        "skms",
        "osp.app",
        "wssyncmldm",
        "sem.",
        "diotek",
        "hiya",
    ]
    .iter()
    .any(|k| p.contains(k))
    {
        return "Samsung / One UI";
    }
    if ["oplus", "coloros", "oneplus", "heytap", "nearme", "oppo"]
        .iter()
        .any(|k| p.contains(k))
    {
        return "OnePlus / ColorOS";
    }
    if ["miui", "xiaomi", "redmi", "poco"]
        .iter()
        .any(|k| p.contains(k))
    {
        return "Xiaomi / HyperOS";
    }
    if ["huawei", "honor", "hisilicon"]
        .iter()
        .any(|k| p.contains(k))
    {
        return "Huawei / Honor";
    }
    if p.contains("google") || p.contains("android.gms") {
        return "Google";
    }
    if p.contains("facebook") || p.contains("instagram") {
        return "Meta";
    }
    if p.contains("microsoft") || p.contains("skydrive") {
        return "Microsoft";
    }
    if p.contains("amazon") {
        return "Amazon";
    }
    if p.contains("qualcomm") || p.contains("qti") || p.contains("codeaurora") {
        return "Qualcomm";
    }
    if p.contains("mediatek") || p.contains("mtk") {
        return "MediaTek";
    }
    if p.contains("overlay") || p.contains(".rro") {
        return lang.pick("Оверлей", "Overlay");
    }
    list_label(list, lang)
}

#[derive(Debug, Clone)]
pub struct ParsedDescription {
    pub title: String,
    pub preview: String,
    pub full_body: String,
    pub impact: Option<String>,
}

#[must_use]
pub const fn lite_category_title(cat: LiteCategory, lang: Lang) -> &'static str {
    match (cat, lang) {
        (LiteCategory::AdsTrackers, Lang::Ru) => "Реклама, трекеры и телеметрия",
        (LiteCategory::AdsTrackers, Lang::En) => "Ads, Trackers & Telemetry",
        (LiteCategory::PromoBloat, Lang::Ru) => "Навязанное промо и заглушки",
        (LiteCategory::PromoBloat, Lang::En) => "Preinstalled Promo & Stubs",
        (LiteCategory::BackgroundAi, Lang::Ru) => "Фоновые сборщики и ассистенты",
        (LiteCategory::BackgroundAi, Lang::En) => "Background Collectors & Assistants",
    }
}

#[must_use]
pub const fn lite_category_desc(cat: LiteCategory, lang: Lang) -> &'static str {
    match (cat, lang) {
        (LiteCategory::AdsTrackers, Lang::Ru) => {
            "Сбор статистики, рекламные идентификаторы, фоновые логгеры и трекеры."
        }
        (LiteCategory::AdsTrackers, Lang::En) => {
            "Usage analytics, ad personalization frameworks, debug loggers, and trackers."
        }
        (LiteCategory::PromoBloat, Lang::Ru) => {
            "Партнёрские установщики, промо-ленты, форумы и мастера после обновлений."
        }
        (LiteCategory::PromoBloat, Lang::En) => {
            "Partner auto-installers, lockscreen promo feeds, forums, and upgrade wizards."
        }
        (LiteCategory::BackgroundAi, Lang::Ru) => {
            "Фоновый сбор контекста, генераторы подсказок и малополезные фоновые службы."
        }
        (LiteCategory::BackgroundAi, Lang::En) => {
            "Background context harvesters, AI prompt helpers, and non-essential agents."
        }
    }
}

/// Extract clean title, preview body, and optional impact hint from a package description.
#[must_use]
pub fn parse_package_description(
    pkg_id: &str,
    description: &str,
    removal: Removal,
    lang: Lang,
) -> ParsedDescription {
    let raw = description.trim();
    let paragraphs: Vec<&str> = raw
        .split("\n\n")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    let mut title = String::new();
    let mut body_parts: Vec<String> = Vec::new();
    let mut impact: Option<String> = None;

    for (idx, para) in paragraphs.iter().enumerate() {
        if let Some(rest) = para.strip_prefix("Последствия:") {
            impact = Some(rest.trim().to_string());
        } else if let Some(rest) = para.strip_prefix("Рекомендация:") {
            if impact.is_none() {
                impact = Some(rest.trim().to_string());
            }
        } else if para.starts_with("Категория:") || para.starts_with("Ссылки:") {
            // Skip metadata-only paragraphs in card preview.
        } else if idx == 0
            && paragraphs.len() >= 2
            && !para.starts_with("[Нет описания]")
            && !para.starts_with("[Не протестировано]")
            && para.chars().count() <= 80
            && !para.contains('\n')
        {
            title = (*para).to_string();
        } else {
            body_parts.push(para.replace('\n', " "));
        }
    }

    if title.is_empty() {
        let last = pkg_id
            .rsplit('.')
            .next()
            .unwrap_or(pkg_id)
            .replace('_', " ");
        let mut chars = last.chars();
        let cap = match chars.next() {
            None => pkg_id.to_string(),
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        };
        title = match lang {
            Lang::Ru => format!("Служба {cap}"),
            Lang::En => format!("{cap} Service"),
        };
    }

    let full_body = if body_parts.is_empty() {
        if raw.starts_with("[Нет описания]")
            || raw.starts_with("[Не протестировано]")
            || raw.starts_with("[No description]")
        {
            lang.pick(
                "Пакет ещё не протестирован и отсутствует в базе. Отключайте с осторожностью.",
                "This package is untested and not yet in the database. Proceed with caution.",
            )
            .to_string()
        } else {
            raw.replace('\n', " ")
        }
    } else {
        body_parts.join(" ")
    };

    let preview = if full_body.chars().count() > 160 {
        let cut: String = full_body.chars().take(157).collect();
        format!("{cut}...")
    } else {
        full_body.clone()
    };

    if impact.is_none() && lang == Lang::En {
        impact = Some(
            match removal {
                Removal::Recommended => {
                    "Safe to disable/remove for most users without breaking core functions."
                }
                Removal::Advanced => {
                    "Disable only if you do not use this feature or have a replacement."
                }
                Removal::Expert => "Advanced package: disable only if you know what it does.",
                Removal::Unsafe => "WARNING: Critical system component. Do not disable!",
                Removal::Unlisted | Removal::All => {
                    "Not yet tested in the community database. Proceed carefully."
                }
            }
            .to_string(),
        );
    }

    ParsedDescription {
        title,
        preview,
        full_body,
        impact,
    }
}
