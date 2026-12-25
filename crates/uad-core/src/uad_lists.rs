use crate::CACHE_DIR;
use crate::utils::{format_diff_time_from_now, last_modified_date};
use log::warn;
use retry::{OperationResult, delay::Fixed, retry};
use serde::{Deserialize, Serialize};
use serde_json;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

pub const LIST_FNAME: &str = "uad_lists.json";

#[allow(
    clippy::large_include_file,
    reason = "https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation/discussions/608"
)]
// not `const`, because it's too big
pub static DATA: &str = include_str!("../../../resources/assets/uad_lists.json");

#[allow(
    clippy::large_include_file,
    reason = "Embedded English upstream list enables instant RU/EN switching offline"
)]
pub static DATA_EN: &str = include_str!("../../../translations/en_uad_lists.json");

#[allow(
    clippy::large_include_file,
    reason = "Curated safe telemetry/ads/promo package profile for Simple Mode"
)]
static LITE_PROFILE_JSON: &str = include_str!("../../../translations/lite_profile.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LiteCategory {
    AdsTrackers,
    PromoBloat,
    BackgroundAi,
}

impl LiteCategory {
    pub const ALL: [Self; 3] = [Self::AdsTrackers, Self::PromoBloat, Self::BackgroundAi];
}

#[derive(Deserialize)]
struct LiteProfileRaw {
    ads_trackers: Vec<String>,
    ads_prefixes: Vec<String>,
    promo_bloat: Vec<String>,
    promo_prefixes: Vec<String>,
    background_ai: Vec<String>,
}

struct LiteProfile {
    ads_trackers: HashSet<String>,
    ads_prefixes: Vec<String>,
    promo_bloat: HashSet<String>,
    promo_prefixes: Vec<String>,
    background_ai: HashSet<String>,
}

static LITE_PROFILE: LazyLock<LiteProfile> = LazyLock::new(|| {
    let raw: LiteProfileRaw =
        serde_json::from_str(LITE_PROFILE_JSON).expect("embedded lite_profile.json must be valid");
    LiteProfile {
        ads_trackers: raw.ads_trackers.into_iter().collect(),
        ads_prefixes: raw.ads_prefixes,
        promo_bloat: raw.promo_bloat.into_iter().collect(),
        promo_prefixes: raw.promo_prefixes,
        background_ai: raw.background_ai.into_iter().collect(),
    }
});

/// Classify a package into a curated Simple Mode category.
/// Strictly restricts Simple Mode to `Removal::Recommended` packages.
#[must_use]
pub fn classify_lite_package(pkg_id: &str, removal: Removal) -> Option<LiteCategory> {
    if removal != Removal::Recommended {
        return None;
    }
    let profile = &*LITE_PROFILE;
    if profile.ads_trackers.contains(pkg_id)
        || profile
            .ads_prefixes
            .iter()
            .any(|prefix| pkg_id.starts_with(prefix))
    {
        return Some(LiteCategory::AdsTrackers);
    }
    if profile.promo_bloat.contains(pkg_id)
        || profile
            .promo_prefixes
            .iter()
            .any(|prefix| pkg_id.starts_with(prefix))
    {
        return Some(LiteCategory::PromoBloat);
    }
    if profile.background_ai.contains(pkg_id) {
        return Some(LiteCategory::BackgroundAi);
    }
    None
}

#[derive(Deserialize, Debug, Clone, PartialEq, Hash, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Package {
    pub list: UadList,
    pub description: String,
    pub dependencies: Vec<String>,
    pub needed_by: Vec<String>,
    labels: Vec<String>,
    pub removal: Removal,
}

#[derive(Default, Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UadList {
    #[default]
    All,
    Aosp,
    Carrier,
    Google,
    Misc,
    Oem,
    Pending,
    Unlisted,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum UadListState {
    #[default]
    Downloading,
    Done,
    Failed,
}

impl std::fmt::Display for UadListState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let date = last_modified_date(CACHE_DIR.join(LIST_FNAME));
        let s = match self {
            Self::Downloading => "Проверка обновлений...".to_string(),
            Self::Done => format!("Готово (обновлено {})", format_diff_time_from_now(date)),
            Self::Failed => "Не удалось обновить список!".to_string(),
        };
        write!(f, "{s}")
    }
}

impl UadList {
    pub const ALL: [Self; 8] = [
        Self::All,
        Self::Aosp,
        Self::Carrier,
        Self::Google,
        Self::Misc,
        Self::Oem,
        Self::Pending,
        Self::Unlisted,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "Все списки",
            Self::Aosp => "AOSP",
            Self::Carrier => "Оператор",
            Self::Google => "Google",
            Self::Misc => "Разное",
            Self::Oem => "OEM",
            Self::Pending => "На проверке",
            Self::Unlisted => "Нет в базе",
        }
    }
}

impl std::fmt::Display for UadList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<UadList> for Cow<'_, str> {
    fn from(list: UadList) -> Self {
        Cow::Borrowed(list.as_str())
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageState {
    All,
    #[default]
    Enabled,
    Uninstalled,
    Disabled,
}

impl PackageState {
    pub const ALL: [Self; 4] = [Self::All, Self::Enabled, Self::Uninstalled, Self::Disabled];
}

impl std::fmt::Display for PackageState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::All => "Все статусы",
                Self::Enabled => "Включено",
                Self::Uninstalled => "Удалено",
                Self::Disabled => "Отключено",
            }
        )
    }
}

pub trait Opposite {
    fn opposite(&self, disable: bool) -> PackageState;
}

impl Opposite for PackageState {
    fn opposite(&self, disable: bool) -> Self {
        match self {
            Self::Enabled => {
                if disable {
                    Self::Disabled
                } else {
                    Self::Uninstalled
                }
            }
            Self::Uninstalled | Self::Disabled => Self::Enabled,
            Self::All => Self::All,
        }
    }
}

// Bad names. To be changed!
#[derive(Default, Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Removal {
    #[default]
    Recommended,
    Advanced,
    Expert,
    Unsafe,
    Unlisted,
    All,
}

impl Removal {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Recommended,
        Self::Advanced,
        Self::Expert,
        Self::Unsafe,
        Self::Unlisted,
    ];
    pub const CATEGORIES: [Self; 5] = [
        Self::Recommended,
        Self::Advanced,
        Self::Expert,
        Self::Unsafe,
        Self::Unlisted,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "Все категории",
            Self::Recommended => "Рекомендуется",
            Self::Advanced => "Продвинутый",
            Self::Expert => "Эксперт",
            Self::Unsafe => "Опасно",
            Self::Unlisted => "Нет в базе",
        }
    }
}

impl std::fmt::Display for Removal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Removal> for Cow<'_, str> {
    fn from(list: Removal) -> Self {
        Cow::Borrowed(list.as_str())
    }
}

pub type PackageHashMap = HashMap<String, Package>;

/// Load the embedded English upstream package list for instant RU/EN switching.
#[must_use]
pub fn load_en_debloat_lists() -> PackageHashMap {
    serde_json::from_str(DATA_EN).expect("embedded English debloat list must be valid")
}

pub fn load_debloat_lists(remote: bool) -> Result<PackageHashMap, PackageHashMap> {
    let cached_uad_lists = CACHE_DIR.join(LIST_FNAME);
    let Some(repo_slug) = crate::utils::FORK_GITHUB_REPO else {
        return Ok(serde_json::from_str(DATA).expect("embedded debloat list must be valid"));
    };
    if !remote {
        return Ok(get_local_lists(&cached_uad_lists));
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .build()
        .into();
    retry(Fixed::from_millis(1000).take(60), || {
        match agent
            .get(format!(
                "https://raw.githubusercontent.com/{repo_slug}/main/resources/assets/{LIST_FNAME}"
            ))
            .call()
        {
            Ok(mut response) => {
                // https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation/discussions/608
                let text = match response
                    .body_mut()
                    .with_config()
                    .limit(8 * 1024 * 1024)
                    .read_to_string()
                {
                    Ok(text) => text,
                    Err(ureq::Error::BodyExceedsLimit(_)) => {
                        warn!("remote list is bigger than 8MiB");
                        return OperationResult::Err(());
                    }
                    Err(e) => {
                        warn!("Could not read remote debloat list: {e}");
                        return OperationResult::Retry(());
                    }
                };
                match parse_and_cache_list(&text, &cached_uad_lists) {
                    Ok(list) => OperationResult::Ok(list),
                    Err(e) => {
                        warn!("Remote debloat list is not valid: {e}");
                        OperationResult::Err(())
                    }
                }
            }
            Err(e) => {
                warn!("Could not load remote debloat list: {e}");
                OperationResult::Retry(())
            }
        }
    })
    .map_err(|_| get_local_lists(&cached_uad_lists))
}

fn parse_and_cache_list(
    text: &str,
    cache_path: &Path,
) -> Result<PackageHashMap, serde_json::Error> {
    let list = serde_json::from_str(text)?;
    // Invalid downloads must not overwrite a usable cached list.
    if let Err(e) = fs::write(cache_path, text) {
        warn!("Could not cache remote debloat list: {e}");
    }
    Ok(list)
}

fn get_local_lists(cache_path: &Path) -> PackageHashMap {
    if let Ok(text) = fs::read_to_string(cache_path) {
        match serde_json::from_str(&text) {
            Ok(list) => return list,
            Err(e) => warn!("Cached debloat list is not valid: {e}"),
        }
    }
    serde_json::from_str(DATA).expect("embedded debloat list must be valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const TEST_LIST: &str = r#"{
        "com.example.app": {
            "list": "Misc", "description": "Test package", "removal": "Recommended",
            "dependencies": [], "neededBy": [], "labels": []
        }
    }"#;

    #[test]
    fn invalid_download_preserves_cached_list() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(LIST_FNAME);
        fs::write(&path, TEST_LIST).unwrap();
        for invalid in ["{", r#"{"com.example.app": {}}"#] {
            assert!(parse_and_cache_list(invalid, &path).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), TEST_LIST);
        }
    }

    #[test]
    fn valid_download_is_cached_and_used_offline() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(LIST_FNAME);
        let downloaded = parse_and_cache_list(TEST_LIST, &path).unwrap();
        assert_eq!(get_local_lists(&path), downloaded);
        assert_eq!(downloaded.len(), 1);
        assert!(downloaded.contains_key("com.example.app"));
    }

    #[test]
    fn missing_or_invalid_cache_falls_back_to_embedded_list() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(LIST_FNAME);
        let embedded: PackageHashMap = serde_json::from_str(DATA).unwrap();
        assert_eq!(get_local_lists(&path), embedded);
        fs::write(&path, "invalid JSON").unwrap();
        assert_eq!(get_local_lists(&path), embedded);
    }

    #[test]
    fn lite_profile_strictly_requires_recommended_removal() {
        assert_eq!(
            classify_lite_package("com.oplus.statistics.rom", Removal::Recommended),
            Some(LiteCategory::AdsTrackers)
        );
        assert_eq!(
            classify_lite_package("com.oplus.statistics.rom", Removal::Unsafe),
            None
        );
        assert_eq!(
            classify_lite_package("android.autoinstalls.config.oneplus", Removal::Recommended),
            Some(LiteCategory::PromoBloat)
        );
        assert_eq!(
            classify_lite_package(
                "com.android.theme.font.notoserifsource",
                Removal::Recommended
            ),
            None
        );
    }

    #[test]
    fn cache_write_failure_does_not_discard_a_valid_download() {
        let dir = tempdir().unwrap();
        // A directory cannot be overwritten with the downloaded JSON.
        let downloaded = parse_and_cache_list(TEST_LIST, dir.path()).unwrap();
        assert!(downloaded.contains_key("com.example.app"));
        assert!(dir.path().is_dir());
    }

    #[test]
    fn test_parse_json() {
        let _: PackageHashMap = serde_json::from_str(DATA).expect("Unable to parse");
    }
}
