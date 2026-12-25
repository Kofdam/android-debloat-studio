# -*- coding: utf-8 -*-
"""
Локальный сервер Android Debloat Studio (веб-версия для Safari).
Использует те же базы пакетов и ту же логику запросов ADB, что и Rust-версия.
"""
import json
import os
import shutil
import subprocess
import threading
import urllib.parse
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = 8765
BASE_DIR = os.path.dirname(os.path.abspath(__file__))
_PARENT_DIR = os.path.dirname(BASE_DIR)
if os.path.exists(os.path.join(_PARENT_DIR, "resources", "assets", "uad_lists.json")):
    RUST_REPO_DIR = _PARENT_DIR
else:
    RUST_REPO_DIR = os.path.join(BASE_DIR, "universal-android-debloater-next-generation")
BACKUPS_DIR = os.path.join(BASE_DIR, "backups")
os.makedirs(BACKUPS_DIR, exist_ok=True)

RU_DB_PATH = os.path.join(RUST_REPO_DIR, "resources", "assets", "uad_lists.json")
EN_DB_PATH = os.path.join(RUST_REPO_DIR, "translations", "en_uad_lists.json")
LITE_PROFILE_PATH = os.path.join(RUST_REPO_DIR, "translations", "lite_profile.json")

PACKAGES_DB = {}
EN_DB = {}
LITE_PROFILE = {
    "ads_trackers": set(),
    "ads_prefixes": [],
    "promo_bloat": set(),
    "promo_prefixes": [],
    "background_ai": set(),
}


def resolve_adb_path():
    which_adb = shutil.which("adb")
    if which_adb:
        return which_adb
    candidates = [
        os.path.join(BASE_DIR, "platform-tools", "adb.exe"),
        os.path.join(BASE_DIR, "platform-tools", "adb"),
        os.path.join(RUST_REPO_DIR, "platform-tools", "adb.exe"),
        os.path.join(RUST_REPO_DIR, "platform-tools", "adb"),
        "/opt/homebrew/bin/adb",
        "/usr/local/bin/adb",
        os.path.expanduser("~/Library/Android/sdk/platform-tools/adb"),
        os.path.expandvars(r"%LOCALAPPDATA%\Android\Sdk\platform-tools\adb.exe"),
    ]
    for c in candidates:
        if os.path.isfile(c) and (os.name == "nt" or os.access(c, os.X_OK)):
            return c
    return "adb"


ADB_PATH = resolve_adb_path()


def load_db():
    global PACKAGES_DB, EN_DB, LITE_PROFILE
    if os.path.exists(RU_DB_PATH):
        try:
            with open(RU_DB_PATH, "r", encoding="utf-8") as f:
                PACKAGES_DB = json.load(f)
        except Exception as e:
            print("Ошибка загрузки RU базы:", e)
    if os.path.exists(EN_DB_PATH):
        try:
            with open(EN_DB_PATH, "r", encoding="utf-8") as f:
                EN_DB = json.load(f)
        except Exception as e:
            print("Ошибка загрузки EN базы:", e)
    if os.path.exists(LITE_PROFILE_PATH):
        try:
            with open(LITE_PROFILE_PATH, "r", encoding="utf-8") as f:
                raw = json.load(f)
                LITE_PROFILE = {
                    "ads_trackers": set(raw.get("ads_trackers", [])),
                    "ads_prefixes": list(raw.get("ads_prefixes", [])),
                    "promo_bloat": set(raw.get("promo_bloat", [])),
                    "promo_prefixes": list(raw.get("promo_prefixes", [])),
                    "background_ai": set(raw.get("background_ai", [])),
                }
        except Exception as e:
            print("Ошибка загрузки lite_profile:", e)


load_db()


def classify_lite_package(pkg_id, removal):
    if removal != "Recommended":
        return None
    if pkg_id in LITE_PROFILE["ads_trackers"] or any(
        pkg_id.startswith(px) for px in LITE_PROFILE["ads_prefixes"]
    ):
        return "ads_trackers"
    if pkg_id in LITE_PROFILE["promo_bloat"] or any(
        pkg_id.startswith(px) for px in LITE_PROFILE["promo_prefixes"]
    ):
        return "promo_bloat"
    if pkg_id in LITE_PROFILE["background_ai"]:
        return "background_ai"
    return None


def detect_vendor(pkg_id, uad_list="", lang="ru"):
    p = pkg_id.lower()
    if any(k in p for k in ["samsung", "sec.", "knox", "skms", "osp.app", "wssyncmldm", "sem.", "diotek", "hiya"]):
        return "Samsung / One UI"
    if any(k in p for k in ["oplus", "coloros", "oneplus", "heytap", "nearme", "oppo"]):
        return "OnePlus / ColorOS"
    if any(k in p for k in ["miui", "xiaomi", "redmi", "poco"]):
        return "Xiaomi / HyperOS"
    if any(k in p for k in ["huawei", "honor", "hisilicon"]):
        return "Huawei / Honor"
    if "google" in p or "android.gms" in p:
        return "Google"
    if "facebook" in p or "instagram" in p:
        return "Meta"
    if "microsoft" in p or "skydrive" in p:
        return "Microsoft"
    if "amazon" in p:
        return "Amazon"
    if "qualcomm" in p or "qti" in p or "codeaurora" in p:
        return "Qualcomm"
    if "mediatek" in p or "mtk" in p:
        return "MediaTek"
    if "overlay" in p or ".rro" in p:
        return "Оверлей" if lang == "ru" else "Overlay"

    list_names_ru = {
        "Aosp": "AOSP",
        "Carrier": "Оператор",
        "Google": "Google",
        "Misc": "Разное",
        "Oem": "OEM",
        "Pending": "На проверке",
        "Unlisted": "Не протестировано",
    }
    list_names_en = {
        "Aosp": "AOSP",
        "Carrier": "Carrier",
        "Google": "Google",
        "Misc": "Misc",
        "Oem": "OEM",
        "Pending": "Pending",
        "Unlisted": "Untested",
    }
    if lang == "en":
        return list_names_en.get(uad_list, "System")
    return list_names_ru.get(uad_list, "Система")


def parse_description(pkg_id, raw_desc, removal, lang="ru"):
    raw = (raw_desc or "").strip()
    paragraphs = [p.strip() for p in raw.split("\n\n") if p.strip()]
    title = ""
    body_parts = []
    impact = None

    for idx, para in enumerate(paragraphs):
        if para.startswith("Последствия:"):
            impact = para[len("Последствия:") :].strip()
        elif para.startswith("Рекомендация:"):
            if impact is None:
                impact = para[len("Рекомендация:") :].strip()
        elif para.startswith(("Категория:", "Ссылки:")):
            continue
        elif (
            idx == 0
            and len(paragraphs) >= 2
            and not para.startswith(("[Нет описания]", "[Не протестировано]"))
            and len(para) <= 80
            and "\n" not in para
        ):
            title = para
        else:
            body_parts.append(para.replace("\n", " "))

    if not title:
        short = pkg_id.rsplit(".", 1)[-1].replace("_", " ").capitalize()
        title = f"Служба {short}" if lang == "ru" else f"{short} Service"

    if not body_parts:
        if raw.startswith(("[Нет описания]", "[Не протестировано]", "[No description]")):
            full_body = (
                "Пакет ещё не протестирован и отсутствует в базе. Отключайте с осторожностью."
                if lang == "ru"
                else "This package is untested and not yet in the database. Proceed with caution."
            )
        else:
            full_body = raw.replace("\n", " ")
    else:
        full_body = " ".join(body_parts)

    if impact is None:
        if lang == "ru":
            impact_map = {
                "Recommended": "Безопасно к отключению, не влияет на основные функции телефона.",
                "Advanced": "Отключайте, только если не пользуетесь этой функцией или есть замена.",
                "Expert": "Продвинутый уровень: отключайте только при понимании последствий.",
                "Unsafe": "ВНИМАНИЕ: Системный компонент. Отключение не рекомендуется!",
            }
            impact = impact_map.get(removal, "Пакет отсутствует в базе проверенных служб.")
        else:
            impact_map_en = {
                "Recommended": "Safe to disable/remove for most users without breaking core functions.",
                "Advanced": "Disable only if you do not use this feature or have a replacement.",
                "Expert": "Advanced package: disable only if you know what it does.",
                "Unsafe": "WARNING: Critical system component. Do not disable!",
            }
            impact = impact_map_en.get(removal, "Not yet tested in the community database. Proceed carefully.")

    return title, full_body, impact


CACHE_LOCK = threading.Lock()
CACHED_PACKAGES = []
CACHED_DEVICE = {}
CURRENT_DEVICE_SERIAL = None


def run_adb(args):
    cmd = [ADB_PATH] + args
    try:
        res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=12)
        return res.returncode, res.stdout.strip(), res.stderr.strip()
    except subprocess.TimeoutExpired:
        return -1, "", "Таймаут выполнения команды ADB"
    except Exception as e:
        return -1, "", str(e)


def get_connected_serial():
    code, devices_out, _ = run_adb(["devices"])
    if code != 0:
        return None
    for line in devices_out.splitlines()[1:]:
        parts = line.split()
        if len(parts) >= 2 and parts[1] == "device":
            return parts[0]
    return None


def parse_pkg_lines(out):
    pkgs = set()
    for line in out.splitlines():
        if line.startswith("package:"):
            pkg = line[len("package:") :].strip()
            if pkg:
                pkgs.add(pkg)
    return pkgs


def get_device_info():
    global CACHED_DEVICE, CURRENT_DEVICE_SERIAL
    serial = get_connected_serial()
    if not serial:
        with CACHE_LOCK:
            CURRENT_DEVICE_SERIAL = None
        return {"connected": False, "error": "Телефон не подключен или не авторизован"}

    device_changed = False
    with CACHE_LOCK:
        if CURRENT_DEVICE_SERIAL != serial:
            CURRENT_DEVICE_SERIAL = serial
            device_changed = True

    def sh(prop):
        _, out, _ = run_adb(["-s", serial, "shell", "getprop", prop])
        return out.strip()

    model = sh("ro.product.model")
    brand = sh("ro.product.brand")
    mfr = sh("ro.product.manufacturer")
    build_id = sh("ro.build.display.id")
    android_ver = sh("ro.build.version.release")
    security = sh("ro.build.version.security_patch")

    battery = "Неизвестно"
    _, batt_out, _ = run_adb(["-s", serial, "shell", "dumpsys", "battery"])
    for bline in batt_out.splitlines():
        if "level:" in bline:
            battery = bline.split(":")[-1].strip() + "%"
            break

    info = {
        "connected": True,
        "serial": serial,
        "model": model,
        "brand": brand,
        "manufacturer": mfr,
        "build_id": build_id,
        "android": android_ver,
        "security": security,
        "battery": battery,
    }
    with CACHE_LOCK:
        CACHED_DEVICE = info

    if device_changed:
        refresh_packages_from_adb()

    return info


def refresh_packages_from_adb():
    """Считать пакеты с устройства по точно такой же логике, как в Rust (uad-core)."""
    global CACHED_PACKAGES, CURRENT_DEVICE_SERIAL
    load_db()
    serial = get_connected_serial()
    if not serial:
        with CACHE_LOCK:
            CURRENT_DEVICE_SERIAL = None
            CACHED_PACKAGES = []
        return []

    with CACHE_LOCK:
        CURRENT_DEVICE_SERIAL = serial

    def pm(extra):
        _, out, _ = run_adb(["-s", serial, "shell", "pm", "list", "packages"] + extra)
        return parse_pkg_lines(out)

    all_sys = pm(["-s", "-u"])
    ena_sys = pm(["-s", "-e"])
    dis_sys = pm(["-s", "-d"])

    all_3rd = pm(["-3", "-u"])
    ena_3rd = pm(["-3", "-e"])
    dis_3rd = pm(["-3", "-d"])

    unified_ids = set(all_sys)
    for p in all_3rd:
        if p in PACKAGES_DB or p in dis_3rd:
            unified_ids.add(p)

    enabled_all = ena_sys | ena_3rd
    disabled_all = dis_sys | dis_3rd

    result = []
    for pkg_id in sorted(unified_ids, key=lambda x: x.lower()):
        ru_entry = PACKAGES_DB.get(pkg_id)
        en_entry = EN_DB.get(pkg_id)

        if ru_entry:
            removal = ru_entry.get("removal", "Unlisted")
            uad_list = ru_entry.get("list", "Unlisted")
            raw_ru = ru_entry.get("description", "")
        else:
            removal = "Unlisted"
            uad_list = "Unlisted"
            raw_ru = "[Не протестировано]: этого пакета ещё нет в базе проверенных служб"

        raw_en = (en_entry or {}).get("description", "") or raw_ru

        name_ru, desc_ru, impact_ru = parse_description(pkg_id, raw_ru, removal, "ru")
        name_en, desc_en, impact_en = parse_description(pkg_id, raw_en, removal, "en")

        if removal == "Recommended":
            risk = "safe"
        elif removal in ("Advanced", "Expert"):
            risk = "caution"
        elif removal == "Unsafe":
            risk = "danger"
        else:
            risk = "unlisted"

        if pkg_id in enabled_all:
            status = "enabled"
        elif pkg_id in disabled_all:
            status = "disabled"
        else:
            status = "uninstalled"

        result.append(
            {
                "id": pkg_id,
                "name_ru": name_ru,
                "desc_ru": desc_ru,
                "impact": impact_ru,
                "category": detect_vendor(pkg_id, uad_list, "ru"),
                "name_en": name_en,
                "desc_en": desc_en,
                "impact_en": impact_en,
                "category_en": detect_vendor(pkg_id, uad_list, "en"),
                "risk": risk,
                "removal": removal,
                "uad_list": uad_list,
                "lite_category": classify_lite_package(pkg_id, removal),
                "can_delete_permanently": (
                    (pkg_id in all_3rd)
                    and (pkg_id not in all_sys)
                    and (removal != "Unsafe")
                    and (uad_list in ("Oem", "Google", "Carrier") or pkg_id == "com.amazon.appmanager")
                ),
                "status": status,
                "is_system": pkg_id in all_sys,
            }
        )

    risk_order = {"safe": 0, "caution": 1, "unlisted": 2, "danger": 3}
    result.sort(key=lambda x: (risk_order.get(x["risk"], 9), x["id"].lower()))

    with CACHE_LOCK:
        CACHED_PACKAGES = result
    return result


def get_packages(force_refresh=False):
    current_serial = get_connected_serial()
    with CACHE_LOCK:
        if (
            CACHED_PACKAGES
            and not force_refresh
            and CURRENT_DEVICE_SERIAL == current_serial
            and current_serial is not None
        ):
            return list(CACHED_PACKAGES)
    return refresh_packages_from_adb()


class DebloatHandler(BaseHTTPRequestHandler):
    def send_json(self, data, status=200):
        body = json.dumps(data, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path

        if path == "/favicon.ico":
            self.send_response(204)
            self.end_headers()
            return

        if path in ("/", "/index.html"):
            html_path = os.path.join(BASE_DIR, "index.html")
            if os.path.exists(html_path):
                with open(html_path, "rb") as f:
                    content = f.read()
                self.send_response(200)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                self.send_header("Content-Length", str(len(content)))
                self.send_header("Connection", "close")
                self.end_headers()
                self.wfile.write(content)
            else:
                self.send_response(404)
                self.end_headers()

        elif path == "/api/device":
            self.send_json(get_device_info())

        elif path == "/api/packages":
            qs = urllib.parse.parse_qs(parsed.query)
            refresh = "refresh" in qs and qs["refresh"][0] == "1"
            self.send_json(get_packages(force_refresh=refresh))

        elif path == "/api/backups":
            files = []
            for f in sorted(os.listdir(BACKUPS_DIR), reverse=True):
                if f.endswith(".json"):
                    fpath = os.path.join(BACKUPS_DIR, f)
                    try:
                        with open(fpath, "r", encoding="utf-8") as bfile:
                            bdata = json.load(bfile)
                            files.append(
                                {
                                    "filename": f,
                                    "timestamp": bdata.get("timestamp", f),
                                    "device": bdata.get("device", {}).get("model", "Android"),
                                    "total_packages": len(bdata.get("packages", [])),
                                }
                            )
                    except Exception:
                        pass
            self.send_json(files)

        else:
            self.send_response(404)
            self.end_headers()

    def do_POST(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path
        length = int(self.headers.get("Content-Length", 0))
        body = self.rfile.read(length).decode("utf-8") if length > 0 else "{}"
        try:
            req_data = json.loads(body)
        except Exception:
            req_data = {}

        serial = get_connected_serial()

        if path == "/api/backup":
            info = get_device_info()
            pkgs = get_packages(force_refresh=True)
            ts = datetime.now().strftime("%Y%m%d_%H%M%S")
            filename = f"backup_{ts}.json"
            fpath = os.path.join(BACKUPS_DIR, filename)
            backup_content = {
                "timestamp": datetime.now().strftime("%d.%m.%Y %H:%M:%S"),
                "device": info,
                "packages": pkgs,
            }
            with open(fpath, "w", encoding="utf-8") as f:
                json.dump(backup_content, f, indent=2, ensure_ascii=False)
            self.send_json(
                {
                    "success": True,
                    "filename": filename,
                    "timestamp": backup_content["timestamp"],
                }
            )

        elif path == "/api/action":
            action = req_data.get("action")
            packages = req_data.get("packages", [])
            skip_refresh = bool(req_data.get("skip_refresh", False))
            adb_prefix = ["-s", serial] if serial else []
            results = []

            for pkg in packages:
                res_item = {"pkg": pkg, "success": False, "message": ""}
                if action == "disable":
                    code, out, err = run_adb(
                        adb_prefix + ["shell", "pm", "disable-user", "--user", "0", pkg]
                    )
                    if code == 0 and "disabled" in out.lower():
                        res_item["success"] = True
                        res_item["message"] = "Успешно отключён"
                    else:
                        c2, o2, e2 = run_adb(
                            adb_prefix + ["shell", "pm", "uninstall", "-k", "--user", "0", pkg]
                        )
                        if c2 == 0 and "success" in o2.lower():
                            res_item["success"] = True
                            res_item["message"] = "Удалён для профиля 0 (обратимо)"
                        else:
                            res_item["message"] = err or e2 or o2 or out

                elif action == "enable":
                    code, out, err = run_adb(
                        adb_prefix + ["shell", "pm", "enable", "--user", "0", pkg]
                    )
                    c2, o2, _ = run_adb(
                        adb_prefix + ["shell", "cmd", "package", "install-existing", "--user", "0", pkg]
                    )
                    if (code == 0 and "enabled" in out.lower()) or (
                        c2 == 0 and "installed" in o2.lower()
                    ):
                        res_item["success"] = True
                        res_item["message"] = "Успешно восстановлен"
                    else:
                        res_item["message"] = err or out or o2

                elif action == "uninstall_permanent":
                    code, out, err = run_adb(adb_prefix + ["shell", "pm", "uninstall", pkg])
                    if code == 0 and "success" in out.lower():
                        res_item["success"] = True
                        res_item["message"] = "Удалено навсегда"
                    else:
                        res_item["message"] = err or out or "Не удалось удалить пакет"

                results.append(res_item)

            if not skip_refresh:
                refresh_packages_from_adb()
            self.send_json({"action": action, "results": results})

        elif path == "/api/restore_backup":
            filename = req_data.get("filename")
            fpath = os.path.join(BACKUPS_DIR, filename)
            if not os.path.exists(fpath):
                self.send_json({"success": False, "error": "Файл бэкапа не найден"}, status=404)
                return

            with open(fpath, "r", encoding="utf-8") as f:
                bdata = json.load(f)

            adb_prefix = ["-s", serial] if serial else []
            restore_results = []
            for item in bdata.get("packages", []):
                pkg = item["id"]
                target_status = item.get("status", "enabled")
                if target_status == "enabled":
                    run_adb(adb_prefix + ["shell", "pm", "enable", "--user", "0", pkg])
                    run_adb(
                        adb_prefix + ["shell", "cmd", "package", "install-existing", "--user", "0", pkg]
                    )
                elif target_status == "disabled":
                    run_adb(adb_prefix + ["shell", "pm", "disable-user", "--user", "0", pkg])
                restore_results.append({"pkg": pkg, "restored_to": target_status})

            refresh_packages_from_adb()
            self.send_json({"success": True, "restored_count": len(restore_results)})

        else:
            self.send_response(404)
            self.end_headers()


def run_server():
    print("Инициализация данных устройства...")
    get_device_info()
    refresh_packages_from_adb()

    server = ThreadingHTTPServer(("0.0.0.0", PORT), DebloatHandler)
    print(f"Сервер Android Debloat Studio запущен: http://127.0.0.1:{PORT}")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nСервер остановлен.")
        server.server_close()


if __name__ == "__main__":
    run_server()
