#![warn(clippy::unwrap_used)]

use crate::{
    adb::{ACommand as AdbCommand, PmListPacksFlag},
    sync::{CorePackage, User},
    uad_lists::{PackageHashMap, PackageState, Removal, UadList},
};
use chrono::{DateTime, offset::Utc};
use csv::Writer;
use log::error;
use std::{
    collections::HashSet,
    fmt, fs,
    path::{Path, PathBuf},
};

/// Canonical shortened name of the application
pub const NAME: &str = "Android Debloat Studio";
/// Full name of the application
pub const FULL_NAME: &str = "Android Debloat Studio";
pub const EXPORT_FILE_NAME: &str = "selection_export.txt";
/// GitHub `owner/repo` of this repository.
pub const FORK_GITHUB_REPO: Option<&str> = Some("Kofdam/android-debloat-studio");

/// Returns `true` if `c` matches the regex `\w`
#[inline]
#[must_use]
pub const fn is_w(c: u8) -> bool {
    // https://github.com/rust-lang/rust/issues/93279
    // https://github.com/rust-lang/rust/issues/83623
    (c == b'_') | c.is_ascii_alphanumeric()
}

/// Returns `true` if `s` matches the regex `^\w+$`
#[must_use]
pub const fn is_all_w_c(s: &[u8]) -> bool {
    let mut i = 0;
    while i < s.len() {
        if !is_w(s[i]) {
            return false;
        }
        i += 1;
    }
    true
}

// Takes a time-stamp parameter,
// for purity and testability.
//
// The TZ is generic, because testing requires UTC,
// while users get the local-aware version.
#[expect(
    clippy::needless_pass_by_value,
    reason = "Timestamps should be fresh, no need to borrow"
)]
#[must_use]
pub fn generate_backup_name<T>(t: DateTime<T>) -> String
where
    T: chrono::TimeZone,
    T::Offset: std::fmt::Display,
{
    t.format("uninstalled_packages_%Y%m%d.csv").to_string()
}

#[derive(Debug, Clone, Copy)]
pub enum Error {
    DialogClosed,
}

fn is_permanently_deletable_pkg(pkg_name: &str, list: UadList, removal: Removal) -> bool {
    !matches!(removal, Removal::Unsafe)
        && (matches!(list, UadList::Oem | UadList::Google | UadList::Carrier)
            || pkg_name == "com.amazon.appmanager")
}

#[must_use]
pub fn fetch_packages(
    uad_lists: &PackageHashMap,
    device_serial: &str,
    user_id: Option<u16>,
) -> Vec<CorePackage> {
    fetch_packages_with_deletable(uad_lists, device_serial, user_id).0
}

#[must_use]
pub fn fetch_packages_with_deletable(
    uad_lists: &PackageHashMap,
    device_serial: &str,
    user_id: Option<u16>,
) -> (Vec<CorePackage>, HashSet<String>) {
    let all_sys_packs = AdbCommand::new()
        .shell(device_serial)
        .pm()
        .list_packages_sys(Some(PmListPacksFlag::IncludeUninstalled), user_id)
        .unwrap_or_default();
    let enabled_sys_packs: HashSet<String> = AdbCommand::new()
        .shell(device_serial)
        .pm()
        .list_packages_sys(Some(PmListPacksFlag::OnlyEnabled), user_id)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let disabled_sys_packs: HashSet<String> = AdbCommand::new()
        .shell(device_serial)
        .pm()
        .list_packages_sys(Some(PmListPacksFlag::OnlyDisabled), user_id)
        .unwrap_or_default()
        .into_iter()
        .collect();

    // Include preload/updatable OEM apps (like OnePlus Brickmode, HeyTap Pictorial, Amazon AppManager)
    // that Android places in `-3` instead of `-s` when they appear in `uad_lists` or are disabled.
    let all_third_packs = AdbCommand::new()
        .shell(device_serial)
        .pm()
        .list_packages_third_party(Some(PmListPacksFlag::IncludeUninstalled), user_id)
        .unwrap_or_default();
    let enabled_third_packs: HashSet<String> = AdbCommand::new()
        .shell(device_serial)
        .pm()
        .list_packages_third_party(Some(PmListPacksFlag::OnlyEnabled), user_id)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let disabled_third_packs: HashSet<String> = AdbCommand::new()
        .shell(device_serial)
        .pm()
        .list_packages_third_party(Some(PmListPacksFlag::OnlyDisabled), user_id)
        .unwrap_or_default()
        .into_iter()
        .collect();

    let all_sys_set: HashSet<String> = all_sys_packs.iter().cloned().collect();
    let all_third_set: HashSet<String> = all_third_packs.iter().cloned().collect();

    let mut seen_packs: HashSet<String> = HashSet::with_capacity(all_sys_packs.len() + 32);
    let mut all_packs: Vec<String> = Vec::with_capacity(all_sys_packs.len() + 32);
    for pack in all_sys_packs {
        if seen_packs.insert(pack.clone()) {
            all_packs.push(pack);
        }
    }
    for pack in all_third_packs {
        if (uad_lists.contains_key(&pack) || disabled_third_packs.contains(&pack))
            && seen_packs.insert(pack.clone())
        {
            all_packs.push(pack);
        }
    }

    let mut description;
    let mut removal;
    let mut state;
    let mut list;
    let mut user_package: Vec<CorePackage> = Vec::new();
    let mut deletable_ids: HashSet<String> = HashSet::new();

    for pack_name in all_packs {
        let p_name = &pack_name;
        description =
            String::from("[Не протестировано]: этого пакета ещё нет в базе проверенных служб");
        removal = Removal::Unlisted;
        state = PackageState::Uninstalled;
        list = UadList::Unlisted;

        if let Some(package) = uad_lists.get(p_name) {
            if !package.description.is_empty() {
                description = package.description.clone();
            }
            removal = package.removal;
            list = package.list;
        }

        if enabled_sys_packs.contains(p_name) || enabled_third_packs.contains(p_name) {
            state = PackageState::Enabled;
        } else if disabled_sys_packs.contains(p_name) || disabled_third_packs.contains(p_name) {
            state = PackageState::Disabled;
        }

        if !all_sys_set.contains(p_name)
            && all_third_set.contains(p_name)
            && is_permanently_deletable_pkg(p_name, list, removal)
        {
            deletable_ids.insert(p_name.clone());
        }

        let package = CorePackage {
            name: p_name.clone(),
            description,
            removal,
            state,
            list,
        };
        user_package.push(package);
    }
    user_package.sort_by_key(|package| package.name.to_lowercase());
    (user_package, deletable_ids)
}

#[must_use]
pub fn setup_uad_dir(dir: &Path) -> PathBuf {
    let dir = dir.join("uad");
    if let Err(e) = fs::create_dir_all(&dir) {
        error!("Can't create directory: {}", dir.display());
        panic!("{e}");
    }
    dir
}

/// Open a directory or file with the system's default file manager.
pub fn open_url(dir: PathBuf) {
    const OPENER: &str = match std::env::consts::OS.as_bytes() {
        b"windows" => "explorer",
        b"macos" => "open",
        // "linux"
        _ => "xdg-open",
    };
    match std::process::Command::new(OPENER).arg(dir).output() {
        Ok(o) => {
            if !o.status.success() {
                // Use lossy conversion for stderr - some systems (like Windows)
                // may output non-UTF8 characters in error messages
                let stderr = String::from_utf8_lossy(&o.stderr);
                let stderr_trimmed = stderr.trim_end();
                if stderr_trimmed.is_empty() {
                    error!("Can't open URL: command failed with no error message");
                } else {
                    error!("Can't open the following URL: {stderr_trimmed}");
                }
            }
        }
        Err(e) => error!("Failed to run command to open the file explorer: {e}"),
    }
}

#[rustfmt::skip]
#[must_use]
pub fn last_modified_date(file: PathBuf) -> DateTime<Utc> {
    fs::metadata(file).map_or_else(|_| Utc::now(), |metadata| match metadata.modified() {
        Ok(time) => time.into(),
        Err(_) => Utc::now(),
    })
}

#[must_use]
pub fn format_diff_time_from_now(date: DateTime<Utc>) -> String {
    let now: DateTime<Utc> = Utc::now();
    let last_update = now - date;
    if last_update.num_days() == 0 {
        if last_update.num_hours() == 0 {
            last_update.num_minutes().to_string() + " мин. назад"
        } else {
            last_update.num_hours().to_string() + " ч. назад"
        }
    } else {
        last_update.num_days().to_string() + " дн. назад"
    }
}

/// Export selected package names.
/// File will be saved in same directory where Android Debloat Studio is located.
pub fn export_selection(package_names: &[String]) -> Result<bool, String> {
    let selected = package_names.join("\n");

    match fs::write(EXPORT_FILE_NAME, selected) {
        Ok(()) => Ok(true),
        Err(err) => Err(err.to_string()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayablePath {
    pub path: PathBuf,
}

impl fmt::Display for DisplayablePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stem = self.path.file_stem().map_or_else(
            || {
                error!("[PATH STEM]: No file stem found");
                "[File steam not found]".to_string()
            },
            |p| {
                if let Ok(stem) = p.to_os_string().into_string() {
                    stem
                } else {
                    error!("[PATH ENCODING]: {}", self.path.display());
                    "[PATH ENCODING ERROR]".to_string()
                }
            },
        );

        write!(f, "{stem}")
    }
}

/// Export uninstalled packages in a csv file.
/// Exported information will contain package name and description.
pub fn export_packages(user: User, phone_packages: &[Vec<CorePackage>]) -> Result<bool, String> {
    let backup_file = generate_backup_name(chrono::Local::now());

    let file = fs::File::create(backup_file).map_err(|err| err.to_string())?;
    let mut wtr = Writer::from_writer(file);

    wtr.write_record(["Пакет", "Описание"])
        .map_err(|err| err.to_string())?;

    let uninstalled_packages: Vec<&CorePackage> = phone_packages[user.index]
        .iter()
        .filter(|p| p.state == PackageState::Uninstalled)
        .collect();

    for package in uninstalled_packages {
        wtr.write_record([&package.name, &package.description.replace('\n', " ")])
            .map_err(|err| err.to_string())?;
    }

    wtr.flush().map_err(|err| err.to_string())?;

    Ok(true)
}

/// Truncate description to fit within max length, taking only the first line
#[must_use]
pub fn truncate_description(desc: &str, max_len: usize) -> String {
    let first_line = desc.split('\n').next().unwrap_or("").trim_end();

    if first_line.chars().count() <= max_len {
        first_line.to_string()
    } else {
        let prefix: String = first_line.chars().take(max_len.saturating_sub(3)).collect();
        format!("{prefix}...")
    }
}

/// Check if package matches search term (checks name and description)
#[must_use]
pub fn matches_search(pkg_name: &str, search_term: &str, pkg_description: Option<&str>) -> bool {
    let search_lower = search_term.to_lowercase();

    if pkg_name.to_lowercase().contains(&search_lower) {
        return true;
    }

    if let Some(description) = pkg_description {
        if description.to_lowercase().contains(&search_lower) {
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn backup_name() {
        assert_eq!(
            generate_backup_name(chrono::Utc.timestamp_millis_opt(0).unwrap()),
            "uninstalled_packages_19700101.csv".to_string()
        );
    }

    #[test]
    fn truncate_cyrillic_description_safely() {
        let text = "Служба телеметрии и аналитики Samsung\nВторая строка";
        assert_eq!(truncate_description(text, 10), "Служба ...");
        assert_eq!(truncate_description("Коротко", 20), "Коротко");
    }
}
