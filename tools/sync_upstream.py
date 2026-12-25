# -*- coding: utf-8 -*-
"""
Синхронизация базы пакетов uad_lists.json с оригинальным репозиторием UAD-ng
и генерация русскоязычной базы с сохранением всех ручных переводов.

Использование:
  python3 tools/sync_upstream.py --sync   # Скачать свежий лист из UAD-ng, показать diff, обновить todo_translate.json и собрать uad_lists.json
  python3 tools/sync_upstream.py --build  # Пересобрать resources/assets/uad_lists.json локально без сети
"""
import argparse
import json
import os
import re
import urllib.request

UPSTREAM_URL = (
    "https://raw.githubusercontent.com/"
    "Universal-Debloater-Alliance/universal-android-debloater-next-generation/"
    "main/resources/assets/uad_lists.json"
)

ROOT_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
UPSTREAM_PATH = os.path.join(ROOT_DIR, "translations", "upstream_uad_lists.json")
OVERRIDES_PATH = os.path.join(ROOT_DIR, "translations", "ru_overrides.json")
CUSTOM_PATH = os.path.join(ROOT_DIR, "translations", "custom_packages.json")
TODO_PATH = os.path.join(ROOT_DIR, "translations", "todo_translate.json")
OUTPUT_LIST_PATH = os.path.join(ROOT_DIR, "resources", "assets", "uad_lists.json")
OUTPUT_EN_LIST_PATH = os.path.join(ROOT_DIR, "translations", "en_uad_lists.json")

LIST_NAMES_RU = {
    "Aosp": "AOSP (базовый Android)",
    "Google": "Google",
    "Oem": "OEM (производитель)",
    "Carrier": "Оператор связи",
    "Misc": "Разное / аппаратные службы",
    "Pending": "На проверке",
}

REMOVAL_NOTES_RU = {
    "Recommended": "Безопасно к отключению/удалению для большинства пользователей.",
    "Advanced": "Можно отключать, если вы не пользуетесь этой функцией или заменили её аналогом.",
    "Expert": "Продвинутый уровень: отключайте, только если точно понимаете последствия.",
    "Unsafe": "ОПАСНО: системный компонент. Удаление может вызвать бутлуп или потерю базовых функций!",
}

EXACT_PHRASES = [
    (r"^preinstalled watchface\.?$", "Предустановленный циферблат."),
    (r"^completely empty package\.?\s*useless\.?$", "Полностью пустой пакет (заглушка). Бесполезен."),
    (r"^a completely useless 0 bytes app\.?$", "Пустое приложение нулевого размера (заглушка)."),
    (r"^not needed,?\s*unused frameworks?$", "Неиспользуемый системный фреймворк, не требуется для работы."),
    (r"^useless frameworks?$", "Неиспользуемый системный фреймворк."),
    (r"^android icon pack only for google pixel or aosp or motorola$", "Набор иконок Android (только для Google Pixel, AOSP или Motorola)."),
    (r"^android color accent only for google pixel or aosp or motorola$", "Цветовой акцент оформления Android (только для Google Pixel, AOSP или Motorola)."),
    (r"^android icon shape only for google pixel or aosp or motorola$", "Форма значков Android (только для Google Pixel, AOSP или Motorola)."),
    (r"^configs to settings auto generated but better keep\.?$", "Автогенерируемые настройки конфигурации. Лучше оставить."),
    (r"^better keep for connectivity\.?$", "Лучше оставить для стабильной работы сети и подключения."),
    (r"^needed for wifi\.?$", "Необходим для корректной работы Wi-Fi."),
    (r"^font\.?$", "Системный шрифт оформления."),
    (r"^live wallpapers\.?$", "Живые (анимированные) обои."),
    (r"^sony themes\.?$", "Темы оформления Sony."),
    (r"^overlay to theme icon security app\.?$", "Оверлей иконки приложения «Безопасность»."),
    (r"^overlay to theme icon clock app\.?$", "Оверлей иконки приложения «Часы»."),
    (r"^wallpaper to theme app\.?$", "Обои для приложения «Темы»."),
    (r"^theme overlay for a spyware app\??$", "Тематический оверлей для фирменного сервиса (возможен сбор телеметрии)."),
    (r"^playautoinstalls\s+autoinstalls a set of oem apps on device setup.*", "PlayAutoInstalls — автоматическая установка партнёрских приложений при первом запуске или сбросе устройства."),
    (r"^a runtime resource overlay \(rro\).*", "Ресурсный оверлей времени выполнения (RRO) — пакет, переопределяющий темы, строки или параметры целевого приложения."),
    (r"^display cutout variant.*", "Эмуляция различных вариантов выреза экрана (чёлки/камеры) для разработчиков."),
]

WORD_RULES = [
    (r"(?i)\b(is )?safe to remove if you don't need it or have replaced it with another app\.?", "Безопасно к удалению, если не пользуетесь или заменили другим приложением."),
    (r"(?i)\bsafe to remove if you('ve| have)? replaced it with another app\.?", "Безопасно к удалению, если вы используете замену."),
    (r"(?i)\botherwise there will be no ([a-z ]+) app on your device\.?", r"Иначе на устройстве не останется приложения: \1."),
    (r"(?i)\bsafe to remove\.?", "Безопасно к удалению."),
    (r"(?i)\bsafe to disable\.?", "Безопасно к отключению."),
    (r"(?i)\bdo not delete this package.*", "НЕ УДАЛЯЙТЕ ЭТОТ ПАКЕТ! Может привести к неработоспособности системы."),
    (r"(?i)\bremoving may cause a bootloop\.?", "Удаление может вызвать циклическую перезагрузку (bootloop)!"),
    (r"(?i)\bmay cause a bootloop\.?", "Может вызвать циклическую перезагрузку (bootloop)."),
    (r"(?i)\bruns in the background\.?", "Работает в фоновом режиме."),
    (r"(?i)\boccasionally runs in the background\.?", "Периодически запускается в фоне."),
    (r"(?i)\bused to send\b", "используется для отправки"),
    (r"(?i)\bused to manage\b", "используется для управления"),
    (r"(?i)\bused for\b", "используется для"),
    (r"(?i)\ballows you to\b", "позволяет"),
    (r"(?i)\benables you to\b", "позволяет"),
    (r"(?i)\blets you\b", "позволяет"),
    (r"(?i)\bprovides\b", "обеспечивает"),
    (r"(?i)\bneeded for\b", "необходим для"),
    (r"(?i)\bneeded to\b", "необходимо для"),
    (r"(?i)\bpre-installed\b", "предустановленное"),
    (r"(?i)\bpreinstalled\b", "предустановленное"),
    (r"(?i)\bsystem app\b", "системное приложение"),
    (r"(?i)\bstock app\b", "штатное приложение"),
    (r"(?i)\bpackage\b", "пакет"),
    (r"(?i)\btelemetry\b", "телеметрия"),
    (r"(?i)\banalytics\b", "аналитика"),
    (r"(?i)\badvertising\b", "реклама"),
    (r"(?i)\bbloatware\b", "навязанный софт"),
    (r"(?i)\bbattery drain\b", "повышенный расход батареи"),
    (r"(?i)\bvoice recorder\b", "диктофон"),
    (r"(?i)\bfile manager\b", "файловый менеджер"),
    (r"(?i)\bpdf viewer\b", "просмотрщик PDF"),
    (r"(?i)\bbrowser\b", "браузер"),
    (r"(?i)\bcamera\b", "камера"),
    (r"(?i)\bcalendar\b", "календарь"),
    (r"(?i)\bgallery\b", "галерея"),
    (r"(?i)\bkeyboard\b", "клавиатура"),
    (r"(?i)\bweather\b", "погода"),
    (r"(?i)\bcalculator\b", "калькулятор"),
    (r"(?i)\bcontacts\b", "контакты"),
    (r"(?i)\boverlay\b", "оверлей оформления"),
    (r"(?i)\bwallpapers?\b", "обои"),
    (r"(?i)\bthemes?\b", "тема оформления"),
    (r"(?i)\bstickers?\b", "стикеры"),
    (r"(?i)\bwidget\b", "виджет"),
]


def detect_vendor_ru(pkg_id, list_type):
    p = pkg_id.lower()
    if any(k in p for k in ["samsung", "sec.", "knox", "skms", "osp.app", "wssyncmldm", "sem.", "diotek", "hiya"]):
        return "Samsung / One UI"
    if any(k in p for k in ["oplus", "coloros", "oneplus", "heytap", "nearme", "oppo"]):
        return "OnePlus / Oppo / ColorOS"
    if any(k in p for k in ["miui", "xiaomi", "redmi", "poco"]):
        return "Xiaomi / Redmi / Poco"
    if any(k in p for k in ["huawei", "honor", "hisilicon"]):
        return "Huawei / Honor"
    if any(k in p for k in ["sony", "semc"]):
        return "Sony"
    if any(k in p for k in ["motorola", "lenovo"]):
        return "Motorola / Lenovo"
    if any(k in p for k in ["lge", "com.lg"]):
        return "LG"
    if any(k in p for k in ["asus"]):
        return "ASUS"
    if any(k in p for k in ["realme"]):
        return "Realme"
    if any(k in p for k in ["vivo", "iqoo"]):
        return "Vivo / iQOO"
    if any(k in p for k in ["lineageos", "cyanogenmod"]):
        return "LineageOS"
    if any(k in p for k in ["google", "android.gms"]):
        return "Google"
    if any(k in p for k in ["facebook", "instagram", "whatsapp"]):
        return "Meta / Facebook"
    if any(k in p for k in ["microsoft", "skydrive", "linkedin"]):
        return "Microsoft"
    if any(k in p for k in ["amazon"]):
        return "Amazon"
    if any(k in p for k in ["qualcomm", "qti", "codeaurora"]):
        return "Qualcomm / Snapdragon"
    if any(k in p for k in ["mediatek", "mtk"]):
        return "MediaTek"
    return LIST_NAMES_RU.get(list_type, "Система")


def translate_description_auto(pkg_id, pkg_data):
    """Автоматический перевод описания из upstream в понятный русский текст."""
    raw = (pkg_data.get("description") or "").strip()
    list_type = pkg_data.get("list", "Misc")
    removal = pkg_data.get("removal", "Expert")

    vendor = detect_vendor_ru(pkg_id, list_type)
    removal_hint = REMOVAL_NOTES_RU.get(removal, "")

    urls = re.findall(r"https?://\S+", raw)
    text_lines = [l.strip() for l in raw.splitlines() if l.strip() and not l.strip().startswith("http")]
    text_clean = " ".join(text_lines).strip()
    text_no_urls = re.sub(r"\(\s*https?://\S+\s*\)", "", text_clean).strip()
    text_no_urls = re.sub(r"https?://\S+", "", text_no_urls).strip()

    if not text_no_urls:
        if "overlay" in pkg_id.lower() or ".rro" in pkg_id.lower():
            base_ru = f"Системный ресурсный оверлей оформления ({vendor})."
        else:
            base_ru = f"Системный компонент ({vendor}). Описание в базе разработчиков пока отсутствует."
    else:
        matched = None
        for pattern, repl in EXACT_PHRASES:
            if re.match(pattern, text_no_urls, re.IGNORECASE):
                matched = repl
                break

        if matched:
            base_ru = matched
        else:
            t = text_no_urls
            for pat, rep in WORD_RULES:
                t = re.sub(pat, rep, t)
            base_ru = t

    parts = [f"Категория: {vendor}", base_ru]
    if removal_hint:
        parts.append(f"Рекомендация: {removal_hint}")
    if urls:
        parts.append("Ссылки:\n" + "\n".join(urls[:3]))

    return "\n\n".join(parts)


def build_russian_uad_lists(upstream_data, overrides_data, custom_data):
    """Собирает итоговый resources/assets/uad_lists.json на русском языке."""
    result = {}
    for pkg_id, pkg_data in upstream_data.items():
        entry = dict(pkg_data)
        override = overrides_data.get(pkg_id)
        if override and override.get("description_ru"):
            entry["description"] = override["description_ru"]
        else:
            entry["description"] = translate_description_auto(pkg_id, pkg_data)
        result[pkg_id] = entry

    for pkg_id, c_data in custom_data.items():
        if pkg_id not in result:
            result[pkg_id] = {
                "list": c_data.get("list", "Oem"),
                "description": c_data.get("description_ru", ""),
                "dependencies": c_data.get("dependencies", []),
                "neededBy": c_data.get("neededBy", []),
                "labels": c_data.get("labels", []),
                "removal": c_data.get("removal", "Expert"),
            }
    return result


def build_english_uad_lists(upstream_data, custom_data):
    """Собирает полную английскую базу (upstream + custom_packages) для переключателя EN."""
    result = {k: dict(v) for k, v in upstream_data.items()}
    for pkg_id, c_data in custom_data.items():
        if pkg_id not in result:
            result[pkg_id] = {
                "list": c_data.get("list", "Oem"),
                "description": c_data.get("description_en", ""),
                "dependencies": c_data.get("dependencies", []),
                "neededBy": c_data.get("neededBy", []),
                "labels": c_data.get("labels", []),
                "removal": c_data.get("removal", "Expert"),
            }
    return result


def compute_diff(old_upstream, new_upstream, overrides_data):
    """Вычисляет разницу между старым и новым списком UAD-ng."""
    old_keys = set(old_upstream.keys())
    new_keys = set(new_upstream.keys())

    added = sorted(new_keys - old_keys)
    removed = sorted(old_keys - new_keys)

    changed_desc = []
    changed_removal = []
    todo = {}

    for k in sorted(new_keys):
        new_item = new_upstream[k]
        new_desc = (new_item.get("description") or "").strip()

        if k not in old_keys:
            todo[k] = {
                "reason": "new",
                "list": new_item.get("list"),
                "removal": new_item.get("removal"),
                "source_en": new_desc,
                "description_ru": translate_description_auto(k, new_item),
            }
            continue

        old_item = old_upstream[k]
        old_desc = (old_item.get("description") or "").strip()
        if old_desc != new_desc:
            changed_desc.append(k)
            todo[k] = {
                "reason": "updated_description",
                "list": new_item.get("list"),
                "removal": new_item.get("removal"),
                "old_en": old_desc,
                "source_en": new_desc,
                "existing_ru": overrides_data.get(k, {}).get("description_ru", ""),
            }
        elif k not in overrides_data:
            todo[k] = {
                "reason": "needs_manual_review",
                "list": new_item.get("list"),
                "removal": new_item.get("removal"),
                "source_en": new_desc,
            }

        if old_item.get("removal") != new_item.get("removal"):
            changed_removal.append((k, old_item.get("removal"), new_item.get("removal")))

    return {
        "added": added,
        "removed": removed,
        "changed_desc": changed_desc,
        "changed_removal": changed_removal,
        "todo": todo,
    }


def main():
    parser = argparse.ArgumentParser(description="Синхронизация и перевод uad_lists.json из UAD-ng")
    parser.add_argument("--sync", action="store_true", help="Скачать свежий список из UAD-ng и показать diff")
    parser.add_argument("--build", action="store_true", help="Локально пересобрать uad_lists.json")
    args = parser.parse_args()

    if not args.sync and not args.build:
        args.build = True

    with open(UPSTREAM_PATH, "r", encoding="utf-8") as f:
        old_upstream = json.load(f)

    if os.path.exists(OVERRIDES_PATH):
        with open(OVERRIDES_PATH, "r", encoding="utf-8") as f:
            overrides_data = json.load(f)
    else:
        overrides_data = {}

    if os.path.exists(CUSTOM_PATH):
        with open(CUSTOM_PATH, "r", encoding="utf-8") as f:
            custom_data = json.load(f)
    else:
        custom_data = {}

    current_upstream = old_upstream

    if args.sync:
        print("Скачиваю свежий uad_lists.json из UAD-ng...")
        req = urllib.request.Request(UPSTREAM_URL, headers={"User-Agent": "UAD-ng-RU-Sync"})
        with urllib.request.urlopen(req, timeout=30) as resp:
            new_upstream = json.loads(resp.read().decode("utf-8"))

        diff = compute_diff(old_upstream, new_upstream, overrides_data)
        print(f"Всего в UAD-ng: {len(new_upstream)} пакетов")
        print(f"  + Новых пакетов: {len(diff['added'])}")
        print(f"  - Удалено пакетов: {len(diff['removed'])}")
        print(f"  ~ Изменилось описаний: {len(diff['changed_desc'])}")
        print(f"  ! Изменился уровень риска: {len(diff['changed_removal'])}")

        for k, old_r, new_r in diff["changed_removal"][:15]:
            print(f"    {k}: {old_r} -> {new_r}")

        with open(UPSTREAM_PATH, "w", encoding="utf-8") as f:
            json.dump(new_upstream, f, indent=2, ensure_ascii=False)

        with open(TODO_PATH, "w", encoding="utf-8") as f:
            json.dump(diff["todo"], f, indent=2, ensure_ascii=False)

        current_upstream = new_upstream
        print(f"Список задач на перевод сохранён в: {TODO_PATH} ({len(diff['todo'])} записей)")

    output_data = build_russian_uad_lists(current_upstream, overrides_data, custom_data)
    with open(OUTPUT_LIST_PATH, "w", encoding="utf-8") as f:
        json.dump(output_data, f, indent=2, ensure_ascii=False)

    en_output_data = build_english_uad_lists(current_upstream, custom_data)
    with open(OUTPUT_EN_LIST_PATH, "w", encoding="utf-8") as f:
        json.dump(en_output_data, f, indent=2, ensure_ascii=False)

    print(
        f"Готово! Сгенерированы {OUTPUT_LIST_PATH} и {OUTPUT_EN_LIST_PATH} "
        f"({len(output_data)} пакетов, ручных переводов: {len(overrides_data)}, кастомных: {len(custom_data)})."
    )


if __name__ == "__main__":
    main()
