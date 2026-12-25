# -*- coding: utf-8 -*-
"""
Генерирует translations/custom_packages.json (новые пакеты Android 15-17 / ColorOS / OnePlus / Qualcomm)
и переводит на русский язык все отсутствующие или недопереведённые описания в translations/ru_overrides.json.
"""
import concurrent.futures
import json
import os
import re
import time
import urllib.parse
import urllib.request

ROOT_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
UPSTREAM_PATH = os.path.join(ROOT_DIR, "translations", "upstream_uad_lists.json")
OVERRIDES_PATH = os.path.join(ROOT_DIR, "translations", "ru_overrides.json")
CUSTOM_PATH = os.path.join(ROOT_DIR, "translations", "custom_packages.json")
CACHE_PATH = os.path.join(ROOT_DIR, "translations", "en_to_ru_cache.json")

REMOVAL_IMPACTS_RU = {
    "Recommended": "Безопасно к отключению, не влияет на основные функции телефона.",
    "Advanced": "Отключайте, только если не пользуетесь этой функцией или есть замена.",
    "Expert": "Продвинутый уровень: отключайте, только если точно понимаете последствия.",
    "Unsafe": "ВНИМАНИЕ: Системный компонент. Отключение может привести к сбоям или bootloop!",
}

# Verified custom packages (Android 15-17, ColorOS/OxygenOS 15-16, Google, Qualcomm)
CUSTOM_SERVICES = {
    "com.android.appsearch.aiseal.config": (
        "Aosp", "Expert",
        "AppSearch AI Seal Configuration",
        "Configuration package for Android AppSearch on-device AI indexing and data isolation.",
        "Конфигурация AppSearch AI Seal",
        "Служебная конфигурация локального индексирования поиска Android AppSearch для защищённых ИИ-функций."
    ),
    "com.android.contactspicker": (
        "Aosp", "Unsafe",
        "Android Contacts Picker",
        "System privacy-preserving Contacts Picker component allowing apps to access only user-selected contacts.",
        "Системный выбор контактов",
        "Системный компонент Android Contacts Picker. Позволяет безопасно передавать приложениям только выбранные контакты без полного доступа к адресной книге."
    ),
    "com.android.eyedropper": (
        "Aosp", "Recommended",
        "System Color Eyedropper",
        "Built-in Android pixel color-picking utility used for theming and developer/UI tools.",
        "Системная пипетка (Eyedropper)",
        "Встроенная системная утилита выбора цвета пикселя с экрана для тем оформления и инструментов интерфейса."
    ),
    "com.android.oemextensions": (
        "Aosp", "Unsafe",
        "Android OEM Extensions",
        "Core Android system bridge enabling manufacturer-specific hardware and framework extensions.",
        "Системные расширения OEM",
        "Системный модуль Android OEM Extensions. Обеспечивает совместимость системных API с аппаратными и программными расширениями производителя."
    ),
    "com.android.privatespace": (
        "Aosp", "Advanced",
        "Android Private Space",
        "Native Android Private Space feature creating an isolated, password-locked area for sensitive apps and files.",
        "Личное пространство (Private Space)",
        "Встроенный компонент Android 15+ «Личное пространство» для создания скрытой изолированной области с отдельным паролем для конфиденциальных приложений."
    ),
    "com.android.virtualization.terminal": (
        "Aosp", "Recommended",
        "Android Linux Terminal",
        "Optional Android Terminal application running a sandboxed Linux VM via the Android Virtualization Framework (AVF).",
        "Терминал Linux (Android AVF)",
        "Опциональное системное приложение Android Terminal для запуска изолированной виртуальной машины Linux (Debian) на Android 16+."
    ),
    "com.android.webapp.service": (
        "Aosp", "Advanced",
        "WebApp System Service",
        "System service supporting progressive web applications (PWAs) and web-app integration.",
        "Системный сервис веб-приложений",
        "Системная служба поддержки веб-приложений (PWA) и их интеграции в оболочку Android."
    ),
    "com.coloros.baseocrscanner": (
        "Oem", "Recommended",
        "ColorOS Base OCR Scanner",
        "Optical character recognition (OCR) engine used by ColorOS/OxygenOS to recognize text on screenshots and images.",
        "Базовый сканер текста (OCR) ColorOS",
        "Движок оптического распознавания текста (OCR) в ColorOS/OxygenOS для копирования текста со скриншотов и изображений."
    ),
    "com.globaldrag.dragplugin": (
        "Oem", "Recommended",
        "Global Drag & Drop Plugin",
        "Plugin enabling cross-app drag-and-drop sharing of text, images, and files across windows.",
        "Плагин глобального перетаскивания (Drag & Drop)",
        "Служебный плагин ColorOS/OnePlus для перетаскивания текста, картинок и файлов между разными окнами и «Полкой контента»."
    ),
    "com.google.android.mosey": (
        "Google", "Advanced",
        "Quick Share Cross-Platform Extension",
        "System extension for Google Quick Share enabling expanded cross-ecosystem wireless file sharing (including AirDrop interoperability).",
        "Расширение Quick Share (Mosey)",
        "Системное расширение Google Quick Share, обеспечивающее расширенную кросс-платформенную передачу файлов поблизости."
    ),
    "com.google.android.verifier": (
        "Google", "Advanced",
        "Android Developer Verifier",
        "Google system service that verifies registered developer identities for sideloaded APKs outside Google Play.",
        "Проверка разработчиков APK (Google Verifier)",
        "Служба безопасности Google, проверяющая подписи и профиль разработчика при установке APK-файлов из сторонних источников."
    ),
    "com.oneplus.oshare": (
        "Oem", "Recommended",
        "OnePlus Share (OShare)",
        "Proprietary peer-to-peer wireless file transfer service between OnePlus, OPPO, and Realme devices.",
        "Быстрая передача файлов OnePlus Share",
        "Фирменная служба быстрой беспроводной передачи файлов OShare между смартфонами OnePlus, OPPO и Realme."
    ),
    "com.oplus.aiassistant": (
        "Oem", "Recommended",
        "ColorOS / OPlus AI Assistant",
        "Built-in OEM AI assistant service providing smart suggestions, screen recognition, and voice actions.",
        "ИИ-ассистент OnePlus / ColorOS",
        "Фирменный ИИ-помощник оболочки ColorOS/OxygenOS (подсказки, анализ экрана и интеллектуальные действия)."
    ),
    "com.oplus.aiseal": (
        "Oem", "Expert",
        "OPlus AI Privacy Seal",
        "On-device security and isolation framework protecting data processed by OPlus AI features.",
        "Защита данных ИИ (OPlus AI Seal)",
        "Системный модуль изоляции и защиты персональных данных при локальной работе фирменных ИИ-функций."
    ),
    "com.oplus.ambient.livealert": (
        "Oem", "Recommended",
        "Live Alerts Capsule",
        "System service rendering interactive Live Alerts capsules around the front camera cutout (timers, music, delivery).",
        "Живые уведомления Live Alerts",
        "Служба интерактивной капсулы уведомлений Live Alerts в статус-баре (таймеры, плеер, статусы заказов)."
    ),
    "com.oplus.appsense": (
        "Oem", "Recommended",
        "OPlus AppSense Analytics",
        "Background service logging app launches and usage behavior for OEM telemetry and optimization routines.",
        "Аналитика приложений AppSense",
        "Фоновый модуль ColorOS для анализа частоты запусков и поведения приложений (сбор статистики и адаптивная оптимизация)."
    ),
    "com.oplus.beaconlink": (
        "Oem", "Recommended",
        "BeaconLink (Bluetooth Voice Call)",
        "Allows short-range Bluetooth Low Energy voice calls and chat without cellular network or Wi-Fi.",
        "BeaconLink (связь без сотовой сети)",
        "Фирменная функция связи по Bluetooth BLE на короткой дистанции без интернета и мобильной сети. Можно отключить, если не пользуетесь."
    ),
    "com.oplus.cell.map": (
        "Oem", "Expert",
        "OPlus Cellular Coverage Map",
        "System radio/cell tower mapping helper used for OEM cellular reception optimization.",
        "Карта базовых станций (Cell Map)",
        "Вспомогательный модуль картографирования вышек и качества сотового покрытия для сетевых оптимизаций прошивки."
    ),
    "com.oplus.cellularqoe": (
        "Oem", "Recommended",
        "Cellular Quality of Experience (QoE)",
        "Telemetry and diagnostic service evaluating mobile network latency and signal quality.",
        "Оценка качества сотовой сети (Cellular QoE)",
        "Сервис фонового мониторинга и телеметрии качества мобильной связи и задержек передачи данных."
    ),
    "com.oplus.colorx": (
        "Oem", "Recommended",
        "ColorX Graphics Enhancement",
        "Graphics enhancement service powering game filters, Frame Plus interpolation, and Hyper HDR features.",
        "Графический движок ColorX (Hyper HDR / Frame Plus)",
        "Служба графических улучшений в играх и видео (игровые фильтры, генерация кадров и Hyper HDR)."
    ),
    "com.oplus.contentportal": (
        "Oem", "Recommended",
        "Content Portal (File Dock)",
        "Background service for ColorOS/OxygenOS File Dock to collect and drag text, images, and files across apps.",
        "Полка контента (File Dock / Content Portal)",
        "Фоновый сервис боковой полки File Dock для быстрого сохранения и перетаскивания текста, фото и документов между приложениями."
    ),
    "com.oplus.devicehub": (
        "Oem", "Recommended",
        "OPlus Device Hub",
        "Central service for discovering and managing linked ecosystem devices (tablets, earbuds, PCs).",
        "Центр устройств экосистемы (Device Hub)",
        "Фирменный центр сопряжения и управления подключёнными устройствами экосистемы OPPO/OnePlus (наушники, планшеты, ПК)."
    ),
    "com.oplus.dfs": (
        "Oem", "Expert",
        "Distributed File System Service",
        "Cross-device distributed file sharing and storage access daemon in ColorOS/OxygenOS.",
        "Распределённая файловая система (DFS)",
        "Системный сервис межустройственного доступа к файлам для функций экосистемы OnePlus/OPPO."
    ),
    "com.oplus.framework.network.drs": (
        "Oem", "Expert",
        "Data Routing Service (DRS)",
        "OPlus network framework managing dynamic data routing and app bandwidth prioritization.",
        "Служба маршрутизации трафика (DRS)",
        "Сетевой компонент прошивки, управляющий динамической маршрутизацией и приоритетами передачи данных."
    ),
    "com.oplus.gleanerservice": (
        "Oem", "Recommended",
        "OPlus Gleaner Information Service",
        "Background information-gleaning service that indexes screen context and notifications for OEM AI suggestions.",
        "Сборщик контекста для ИИ (GleanerService)",
        "Фоновая служба считывания и индексации контекстных данных из уведомлений и экрана для ИИ-функций прошивки."
    ),
    "com.oplus.keyguard.personality.clocks": (
        "Oem", "Recommended",
        "Lockscreen Personality Clocks",
        "Extra stylized clock themes and customization assets for the lockscreen and Always-On Display.",
        "Персональные стили часов экрана блокировки",
        "Набор дополнительных дизайнерских стилей часов для экрана блокировки и Always-On Display."
    ),
    "com.oplus.keyguard.style.widgets": (
        "Oem", "Recommended",
        "Lockscreen Style Widgets",
        "Custom widgets and layout styles displayed on the ColorOS/OxygenOS lockscreen.",
        "Виджеты экрана блокировки",
        "Модуль виджетов и дополнительных элементов оформления экрана блокировки."
    ),
    "com.oplus.matrix": (
        "Oem", "Expert",
        "OPlus Matrix Resource Engine",
        "System performance and resource scheduling backend coordinating CPU/GPU and app priority policies.",
        "Планировщик ресурсов OPlus Matrix",
        "Системный бэкенд распределения ресурсов CPU/GPU и приоритетов запуска приложений в прошивке."
    ),
    "com.oplus.mediaturbo": (
        "Oem", "Advanced",
        "OPlus MediaTurbo",
        "Media optimization daemon for audio/video stream acceleration and hardware playback tuning.",
        "Ускорение медиапотоков MediaTurbo",
        "Системная служба оптимизации аудио- и видеопотоков, улучшающая плавность воспроизведения и синхронизацию звука."
    ),
    "com.oplus.motionsense": (
        "Oem", "Recommended",
        "OPlus Motion Sense",
        "Handles optional motion gestures and air/tilt sensor triggers in ColorOS/OxygenOS.",
        "Жесты движения (Motion Sense)",
        "Служба распознавания жестов движения, подъёма экрана и дополнительных сенсорных сценариев."
    ),
    "com.oplus.nas.acc": (
        "Oem", "Expert",
        "OPlus Network Acceleration (ACC)",
        "Network acceleration submodule of the OPlus NAS connectivity suite.",
        "Сетевое ускорение OPlus NAS (ACC)",
        "Модуль ускорения сетевых соединений из пакета сетевых сервисов OPlus NAS."
    ),
    "com.oplus.nas.data": (
        "Oem", "Expert",
        "OPlus NAS Data Service",
        "Mobile data optimization and background traffic management component of OPlus NAS.",
        "Служба данных OPlus NAS",
        "Компонент управления мобильной передачей данных в составе сетевого стека OPlus NAS."
    ),
    "com.oplus.nas.dds": (
        "Oem", "Expert",
        "OPlus NAS Dual-Data Switching (DDS)",
        "Manages intelligent dual-SIM data switching and link failover.",
        "Умное переключение SIM-данных (NAS DDS)",
        "Модуль автоматического переключения передачи данных между двумя SIM-картами при ухудшении сигнала."
    ),
    "com.oplus.nas.network": (
        "Oem", "Expert",
        "OPlus NAS Network Core",
        "Core background network optimization service in the OPlus NAS connectivity framework.",
        "Ядро сетевых сервисов OPlus NAS",
        "Базовый компонент сетевой подсистемы OPlus NAS для мониторинга и оптимизации каналов связи."
    ),
    "com.oplus.nas.recovery": (
        "Oem", "Expert",
        "OPlus NAS Network Recovery",
        "Detects stalled cellular/Wi-Fi connections and attempts automatic network stack recovery.",
        "Автовосстановление сети (NAS Recovery)",
        "Модуль обнаружения зависших подключений Wi-Fi/LTE и автоматического восстановления связи."
    ),
    "com.oplus.nas.smartcommu": (
        "Oem", "Expert",
        "OPlus NAS Smart Communication",
        "Optimizes cellular modem behavior and handover transitions in poor signal areas.",
        "Умная связь (NAS SmartCommu)",
        "Сервис оптимизации работы модема и переключения между базовыми станциями в зонах слабого приёма."
    ),
    "com.oplus.nas.virtualdata": (
        "Oem", "Expert",
        "OPlus NAS Virtual Data",
        "Handles dual-channel Wi-Fi + mobile data acceleration and virtual link aggregation.",
        "Виртуальный канал данных (NAS VirtualData)",
        "Модуль двухканального ускорения (одновременная работа Wi-Fi и мобильных данных)."
    ),
    "com.oplus.nas.voice": (
        "Oem", "Expert",
        "OPlus NAS Voice Optimization",
        "Handles voice/VoLTE call link stability enhancements inside OPlus NAS.",
        "Оптимизация голосовой связи (NAS Voice)",
        "Модуль повышения стабильности голосовых вызовов и VoLTE в сетевом стеке OPlus NAS."
    ),
    "com.oplus.nearcomm": (
        "Oem", "Recommended",
        "OPlus NearComm Proximity Service",
        "Near-field proximity discovery service for instant connection prompts with nearby OPlus accessories.",
        "Поиск устройств поблизости (NearComm)",
        "Служба быстрого обнаружения находящихся рядом аксессуаров и устройств экосистемы OPPO/OnePlus."
    ),
    "com.oplus.networksense": (
        "Oem", "Expert",
        "OPlus NetworkSense",
        "Monitors network congestion and latency to assist smart Wi-Fi/cellular switching.",
        "Мониторинг сети NetworkSense",
        "Служба анализа загруженности и задержек сети для интеллектуального переключения между Wi-Fi и LTE/5G."
    ),
    "com.oplus.nfcengineertest": (
        "Oem", "Recommended",
        "NFC Engineer Test",
        "Factory engineering diagnostic utility for testing the NFC hardware module.",
        "Инженерный тест NFC",
        "Заводская диагностическая утилита для тестирования модуля NFC. В повседневной работе не требуется."
    ),
    "com.oplus.nwestimate": (
        "Oem", "Recommended",
        "OPlus Network Bandwidth Estimator",
        "Background estimator calculating available network throughput for OEM optimizations and telemetry.",
        "Оценка пропускной способности сети (NWestimate)",
        "Фоновая служба оценки скорости и стабильности текущего интернет-соединения."
    ),
    "com.oplus.plugin": (
        "Oem", "Expert",
        "OPlus Plugin Framework",
        "Internal plugin host used by ColorOS/OxygenOS system modules.",
        "Хост системных плагинов (OPlus Plugin)",
        "Внутренний контейнер для загрузки и работы системных плагинов оболочки ColorOS/OxygenOS."
    ),
    "com.oplus.remotecontrol": (
        "Oem", "Recommended",
        "OPlus Remote Control / Device Link",
        "Supports remote device control features such as PC link (O+ Connect) and smart remote utilities.",
        "Удалённое управление / связь с ПК",
        "Служба удалённого управления смартфоном и взаимодействия с компьютером (O+ Connect / ИК-пульт)."
    ),
    "com.oplus.sandbox.runtime": (
        "Oem", "Unsafe",
        "OPlus Sandbox Runtime",
        "Core system sandbox runtime environment used to isolate privileged OEM services.",
        "Среда песочницы OPlus Sandbox",
        "Системная среда изолированного запуска внутренних сервисов прошивки. Отключать не рекомендуется."
    ),
    "com.oplus.securepay": (
        "Oem", "Unsafe",
        "OPlus SecurePay Protection",
        "Security service monitoring banking and payment environments against tampering or overlay attacks.",
        "Защита платежей SecurePay",
        "Встроенный модуль защиты банковских приложений и электронных платежей от перехвата ввода."
    ),
    "com.oplus.securityguard": (
        "Oem", "Unsafe",
        "OPlus SecurityGuard",
        "Core security monitoring daemon coordinating app threat checks and permission guardrails.",
        "Служба безопасности SecurityGuard",
        "Ядро системной безопасности прошивки ColorOS/OxygenOS, контролирующее угрозы и права приложений."
    ),
    "com.oplus.sense.netprediction": (
        "Oem", "Expert",
        "OPlus Sense Network Prediction",
        "Predictive service anticipating Wi-Fi/cellular signal drops to preload or switch connections smoothly.",
        "Предиктивная оценка сети (NetPrediction)",
        "Аналитический модуль прогнозирования обрывов и ухудшения сигнала Wi-Fi/сотовой сети."
    ),
    "com.oplus.sense.netscore": (
        "Oem", "Expert",
        "OPlus Sense Network Scoring",
        "Scores Wi-Fi and mobile network quality to assist automatic connection ranking.",
        "Оценка качества сетей (NetScore)",
        "Служба рейтинговой оценки качества доступных сетей Wi-Fi и мобильного интернета."
    ),
    "com.oplus.systemui.plugins": (
        "Oem", "Unsafe",
        "ColorOS SystemUI Plugins",
        "System plugin module extending status bar, quick settings, and notification UI components.",
        "Плагины интерфейса SystemUI",
        "Системные плагины шторки уведомлений, панели быстрых настроек и статус-бара."
    ),
    "com.oplus.tai.borderpresearch": (
        "Oem", "Expert",
        "Trinity AI Border Pre-Search",
        "Predicts cell boundary and roaming transitions to keep cellular connectivity stable while moving.",
        "ИИ-поиск сети на границе зон (Border Pre-Search)",
        "Компонент сетевого ИИ (Trinity AI), заранее подготавливающий переключение между вышками и роумингом."
    ),
    "com.oplus.tai.wifiqoe": (
        "Oem", "Expert",
        "Trinity AI Wi-Fi QoE",
        "Evaluates Wi-Fi quality of experience using Trinity AI heuristics for smart network switching.",
        "ИИ-оценка качества Wi-Fi (Trinity AI)",
        "Модуль анализа стабильности и задержек Wi-Fi на базе алгоритмов Trinity AI."
    ),
    "com.oplus.upgradeguide": (
        "Oem", "Recommended",
        "System Upgrade Guide",
        "Post-update welcome wizard showcasing release highlights after a system OTA update.",
        "Мастер после обновления (UpgradeGuide)",
        "Экран приветствия и обзора новых функций, появляющийся после установки обновлений прошивки. Безопасен к отключению."
    ),
    "com.oplus.virtualcomm2": (
        "Oem", "Recommended",
        "OPlus Virtual Communication",
        "Enables cross-device virtual calling, SMS relay, and multi-screen device collaboration.",
        "Межустройственная связь (VirtualComm2)",
        "Сервис сопряжения устройств экосистемы (приём звонков, SMS и буфера обмена между телефоном, планшетом и ПК)."
    ),
    "com.oplus.voice.crs": (
        "Oem", "Recommended",
        "OPlus Voice Call Summary (CRS)",
        "AI voice processing service powering automated call transcription and call recording summaries.",
        "Голосовой ИИ и сводка звонков (Voice CRS)",
        "Служба транскрибации речи и автоматического создания текстовых сводок телефонных звонков."
    ),
    "com.qualcomm.qti.gpudrivers.canoe.api36": (
        "Misc", "Unsafe",
        "Qualcomm Adreno GPU Driver",
        "Critical updatable Qualcomm Adreno graphics driver package for this SoC. Never disable!",
        "Графический драйвер Qualcomm Adreno (GPU)",
        "Критический драйвер графического ускорителя Qualcomm Adreno. Отключение приведёт к сбою графического интерфейса!"
    ),
    "vendor.qti.data.ntnsatapp": (
        "Misc", "Advanced",
        "Qualcomm NTN Satellite Data App",
        "Qualcomm modem service supporting Non-Terrestrial Network (NTN) satellite messaging and data connectivity.",
        "Спутниковая связь Qualcomm (NTN Satellite)",
        "Модемный сервис Qualcomm для передачи данных и экстренных сообщений через спутниковую связь (NTN)."
    ),
    "vendor.qti.frameworks.utils": (
        "Misc", "Unsafe",
        "Qualcomm Framework Utilities",
        "Low-level Qualcomm vendor framework support library required by hardware services.",
        "Системные утилиты Qualcomm Framework",
        "Низкоуровневая служебная библиотека платформы Qualcomm, необходимая для работы аппаратных сервисов."
    ),
}

# 46 system RRO overlays detected on the device
FP_ANIM_NAMES = {
    "ccyh": "Стиль «Волна / Ccyh»",
    "fy": "Стиль «Вспышка / Fy»",
    "halo": "Стиль «Ореол (Halo)»",
    "huanying": "Стиль «Силуэт (Huanying)»",
    "jijian": "Стиль «Минимализм (Jijian)»",
    "jslz": "Стиль «Частицы (Jslz)»",
    "melodicstream": "Стиль «Мелодичный поток»",
    "none": "Без анимации нажатия",
    "qy": "Стиль «Пульсация (Qy)»",
    "sw": "Стиль «Вихрь (Sw)»",
    "xklc": "Стиль «Космос (Xklc)»",
    "xw": "Стиль «Свечение (Xw)»",
}

OTHER_OVERLAYS = [
    ("android.frameworkres.overlay", "Aosp", "Unsafe", "Оверлей ресурсов Android Framework", "Core system framework resource overlay (dimensions, strings, defaults)."),
    ("com.android.ncm.overlay.common", "Aosp", "Expert", "Оверлей сетевого режима NCM", "Resource overlay for USB NCM network tethering mode."),
    ("com.android.nfc.common.overlay", "Aosp", "Expert", "Базовый оверлей NFC", "System resource overlay for NFC controller configuration."),
    ("com.android.nfc.resources.overlay.common", "Aosp", "Expert", "Общие ресурсы NFC (Overlay)", "Common NFC framework resource overlay."),
    ("com.android.nfc.resources.overlay.target", "Aosp", "Expert", "Целевой оверлей NFC", "Target device resource overlay for NFC."),
    ("com.android.systemui.oplus.res.overlay", "Oem", "Unsafe", "Оверлей SystemUI от OnePlus/OPlus", "OEM resource overlay customizing SystemUI status bar, icons, and layout."),
    ("com.android.uwb.resources.overlay.target", "Aosp", "Expert", "Ресурсный оверлей UWB (Target)", "Device-specific resource overlay for Ultra-Wideband (UWB) radio."),
    ("com.android.wifi.resources.overlay.spf", "Aosp", "Unsafe", "Ресурсный оверлей Wi-Fi (SPF)", "System Wi-Fi stack resource overlay for radio parameters."),
    ("com.gms.android.ncm.overlay.common", "Google", "Expert", "GMS оверлей режима NCM", "Google Mobile Services resource overlay for NCM networking."),
    ("com.google.android.overlay.financedcontroller", "Google", "Expert", "Оверлей контроллера рассрочки устройства", "Resource overlay for Google Device Lock / Financed Device Controller."),
    ("com.google.android.overlay.gmsconfig.odad", "Google", "Expert", "Оверлей конфигурации GMS ODAD", "Google Mobile Services configuration overlay for On-Device App Distribution."),
    ("com.google.android.overlay.settings.safetycenter", "Google", "Expert", "Оверлей Центра безопасности", "Resource overlay integrating Google Safety Center into System Settings."),
    ("com.google.android.uwb.resources.overlay.common", "Google", "Expert", "Общий оверлей Google UWB", "Google common resource overlay for Ultra-Wideband (UWB)."),
    ("com.google.android.verifier.overlay", "Google", "Expert", "Оверлей Google Developer Verifier", "Resource overlay for Google sideloaded app developer verifier."),
    ("com.google.android.wifi.resources.overlay.spf", "Google", "Unsafe", "Оверлей Google Wi-Fi (SPF)", "Google mainline Wi-Fi stack resource overlay."),
    ("com.google.android.wifi.resources.overlay.target", "Google", "Unsafe", "Оверлей Google Wi-Fi (Target)", "Target Wi-Fi mainline resource overlay."),
    ("com.oplus.android.overlay.aifunction.cicletosearch", "Oem", "Recommended", "Оверлей «Обвести и найти» (Circle to Search)", "Resource overlay configuring Circle to Search gesture/AI entry points in ColorOS."),
    ("com.oplus.android.overlay.aifunction.common", "Oem", "Expert", "Общий оверлей ИИ-функций ColorOS", "Common OEM resource overlay for system AI UI hooks."),
    ("com.oplus.bootreg.res.overlay", "Oem", "Expert", "Оверлей ресурса начальной настройки", "Resource overlay for OEM initial setup / boot registration wizard."),
    ("com.oplus.contacts.config.overlay", "Oem", "Expert", "Оверлей конфигурации контактов OPlus", "Resource overlay defining OEM contact storage and dialer config flags."),
    ("com.oplus.dtpb.dw.overlay", "Oem", "Expert", "Оверлей оформления OPlus DTPB", "OEM configuration/theme resource overlay."),
    ("com.oplus.framework.res.overlay", "Oem", "Unsafe", "Базовый оверлей фреймворка ColorOS/OPlus", "Core OPlus framework resource overlay. Required for OEM system UI and behaviors."),
    ("com.oplus.overlay.aicore", "Oem", "Expert", "Оверлей OPlus AICore", "Configuration overlay integrating system AI Core capabilities."),
    ("vendor.qti.bluetooth.xpan.overlay.target", "Misc", "Expert", "Оверлей Qualcomm XPAN Bluetooth", "Qualcomm Expanded Personal Area Network (XPAN) Wi-Fi/Bluetooth audio overlay."),
]


def build_custom_packages():
    custom = {}
    for pkg_id, (lst, removal, title_en, body_en, title_ru, body_ru) in CUSTOM_SERVICES.items():
        custom[pkg_id] = {
            "list": lst,
            "removal": removal,
            "dependencies": [],
            "neededBy": [],
            "labels": [],
            "description_en": f"{title_en}\n\n{body_en}",
            "description_ru": f"{title_ru}\n\n{body_ru}\n\nПоследствия: {REMOVAL_IMPACTS_RU[removal]}",
        }

    for pkg_id, lst, removal, title_ru, body_en in OTHER_OVERLAYS:
        title_en = pkg_id.rsplit(".", 1)[-1].title() + " Overlay"
        custom[pkg_id] = {
            "list": lst,
            "removal": removal,
            "dependencies": [],
            "neededBy": [],
            "labels": [],
            "description_en": f"{title_en}\n\n{body_en}",
            "description_ru": (
                f"{title_ru}\n\n"
                f"Системный ресурсный оверлей (RRO), задающий параметры оформления или конфигурации целевого модуля прошивки.\n\n"
                f"Последствия: {REMOVAL_IMPACTS_RU[removal]}"
            ),
        }

    # Generate clean descriptions for all fingerprint animation overlays
    for key, style_ru in FP_ANIM_NAMES.items():
        for kind, kind_ru, kind_en in [
            ("icon", "иконки сканера", "scanner icon"),
            ("press", "анимации нажатия", "press effect"),
        ]:
            pkg_id = f"com.android.systemui.overlay.fingerprint.anim.{key}.{kind}"
            if key == "none" and kind == "icon":
                continue
            custom[pkg_id] = {
                "list": "Oem",
                "removal": "Recommended",
                "dependencies": [],
                "neededBy": [],
                "labels": [],
                "description_en": (
                    f"Fingerprint Animation ({key.title()} {kind.title()})\n\n"
                    f"ColorOS/OxygenOS lockscreen fingerprint {kind_en} visual overlay. Safe to disable if you don't use this animation style."
                ),
                "description_ru": (
                    f"Анимация отпечатка пальца ({style_ru})\n\n"
                    f"Ресурсный оверлей оформления {kind_ru} отпечатка пальца на экране блокировки ColorOS/OxygenOS.\n\n"
                    f"Последствия: {REMOVAL_IMPACTS_RU['Recommended']}"
                ),
            }

    with open(CUSTOM_PATH, "w", encoding="utf-8") as f:
        json.dump(custom, f, indent=2, ensure_ascii=False)
    print(f"Saved {len(custom)} custom packages to {CUSTOM_PATH}")
    return custom


def translate_single(text_en):
    for attempt in range(4):
        try:
            url = "https://translate.googleapis.com/translate_a/single?" + urllib.parse.urlencode({
                "client": "gtx", "sl": "en", "tl": "ru", "dt": "t", "q": text_en
            })
            req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
            with urllib.request.urlopen(req, timeout=15) as r:
                data = json.loads(r.read().decode("utf-8"))
            return "".join(seg[0] for seg in data[0] if seg and seg[0]).strip()
        except Exception:
            time.sleep(0.6 * (attempt + 1))
    return ""


def translate_batch(items):
    """Translate list of (key, clean_text_en) returning dict key -> text_ru."""
    if not items:
        return {}
    if len(items) == 1:
        k, txt = items[0]
        res = translate_single(txt)
        return {k: res} if res else {}

    parts = []
    for idx, (_, txt) in enumerate(items):
        parts.append(txt)
        if idx + 1 < len(items):
            parts.append(f"\n<<<888{idx:03d}>>>\n")
    joined = "".join(parts)

    for attempt in range(3):
        try:
            url = "https://translate.googleapis.com/translate_a/single?" + urllib.parse.urlencode({
                "client": "gtx", "sl": "en", "tl": "ru", "dt": "t", "q": joined
            })
            req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
            with urllib.request.urlopen(req, timeout=20) as r:
                data = json.loads(r.read().decode("utf-8"))
            full_ru = "".join(seg[0] for seg in data[0] if seg and seg[0])
            chunks = re.split(r"\s*<<<\s*888\d{3}\s*>>>\s*", full_ru)
            if len(chunks) == len(items):
                return {items[i][0]: chunks[i].strip() for i in range(len(items))}
        except Exception:
            time.sleep(0.7 * (attempt + 1))

    # Fallback: split in half so we lose zero translations
    mid = len(items) // 2
    out = {}
    out.update(translate_batch(items[:mid]))
    out.update(translate_batch(items[mid:]))
    return out


def strip_and_extract(raw_en):
    urls = re.findall(r"https?://[^\s\)\]>]+", raw_en)
    clean_lines = []
    for line in raw_en.splitlines():
        s = line.strip()
        if not s or re.fullmatch(r"https?://\S+", s):
            continue
        # Remove inline standalone links inside parens like (https://...) without losing prose
        s = re.sub(r"\(\s*https?://\S+\s*\)", "", s).strip()
        s = re.sub(r"\bhttps?://\S+", "", s).strip()
        if s:
            clean_lines.append(s)
    clean_text = "\n".join(clean_lines).strip()
    return clean_text, urls


def empty_description_ru(pkg_id, pkg_data):
    p = pkg_id.lower()
    lst = pkg_data.get("list", "Misc")
    removal = pkg_data.get("removal", "Expert")
    impact = REMOVAL_IMPACTS_RU.get(removal, REMOVAL_IMPACTS_RU["Expert"])

    if "overlay" in p or ".rro" in p:
        title = "Ресурсный оверлей оформления (RRO)"
        body = "Системный пакет ресурсного оверлея (RRO), переопределяющий параметры интерфейса, иконок или конфигурации."
    elif "font" in p:
        title = "Системный шрифт оформления"
        body = "Пакет системного шрифта для интерфейса Android."
    elif "wallpaper" in p:
        title = "Системные обои"
        body = "Встроенный пакет стандартных или живых обоев прошивки."
    elif "gamedriver" in p or "gpudriver" in p:
        title = "Игровой / графический драйвер"
        body = "Драйвер графического ускорителя системы для игр и 3D-приложений."
    elif "navbar" in p or "gestural" in p:
        title = "Настройка панели навигации"
        body = "Системный модуль параметров жестов и нижней панели навигации."
    elif "camera" in p:
        title = "Модуль камеры"
        body = "Штатный компонент или расширение приложения «Камера»."
    elif "logkit" in p:
        title = "Сбор диагностических логов (LogKit)"
        body = "Инженерная утилита записи системных журналов и отчётов об ошибках."
    elif pkg_id == "com.coloros.mcs":
        title = "Служба облачных уведомлений ColorOS (MCS)"
        body = "Фоновый сервис доставки push-уведомлений (Messaging Cloud Service) для фирменных сервисов OPPO/OnePlus/Realme."
    elif "filemanager" in p:
        title = "Штатный файловый менеджер"
        body = "Предустановленный файловый менеджер производителя."
    elif "compass" in p:
        title = "Компас"
        body = "Встроенная утилита компаса и калибровки датчиков ориентации."
    else:
        title = f"Системный компонент ({lst})"
        body = f"Компонент прошивки ({pkg_id}). В оригинальной базе UAD-ng подробное описание отсутствует."

    return f"{title}\n\n{body}\n\nПоследствия: {impact}"


def is_clean_russian(desc_ru):
    if not desc_ru or not desc_ru.strip():
        return False
    # Check broken URL corruption like .музыка
    if re.search(r"https?://[^\s]*[А-Яа-яЁё]", desc_ru):
        return False
    body = " ".join(
        p for p in desc_ru.split("\n\n")
        if not p.startswith(("Последствия:", "Рекомендация:", "Категория:", "Ссылки:", "Служба "))
    )
    en = re.findall(r"[A-Za-z]{3,}", body)
    ru = re.findall(r"[А-Яа-яЁё]{3,}", body)
    if len(en) >= 3 and len(en) > len(ru):
        return False
    if len(en) >= 2 and len(ru) == 0:
        return False
    return True


def make_ru_entry(pkg_id, pkg_data, translated_ru, urls):
    removal = pkg_data.get("removal", "Expert")
    impact = REMOVAL_IMPACTS_RU.get(removal, REMOVAL_IMPACTS_RU["Expert"])
    p = pkg_id.lower()

    # If the translated text is super short (like "Noto Serif / Source Sans Pro"), enrich cleanly
    en_count = len(re.findall(r"[A-Za-z]{3,}", translated_ru))
    ru_count = len(re.findall(r"[А-Яа-яЁё]{3,}", translated_ru))
    if "font" in p and ru_count == 0:
        translated_ru = f"Системный шрифт оформления: {translated_ru}."
    elif en_count >= 2 and ru_count == 0 and len(translated_ru) < 60:
        translated_ru = f"Системный компонент ({translated_ru})."

    # Separate crisp title line when multi-line or long
    lines = [l.strip() for l in translated_ru.splitlines() if l.strip()]
    if len(lines) >= 2 and len(lines[0]) <= 75:
        title = lines[0].rstrip(".:")
        body = " ".join(lines[1:])
        full_text = f"{title}\n\n{body}\n\nПоследствия: {impact}"
    else:
        body = " ".join(lines)
        full_text = f"{body}\n\nПоследствия: {impact}"

    if urls:
        full_text += "\n\nСсылки:\n" + "\n".join(urls[:3])
    return full_text


def main():
    build_custom_packages()

    with open(UPSTREAM_PATH, "r", encoding="utf-8") as f:
        upstream = json.load(f)
    if os.path.exists(OVERRIDES_PATH):
        with open(OVERRIDES_PATH, "r", encoding="utf-8") as f:
            overrides = json.load(f)
    else:
        overrides = {}

    if os.path.exists(CACHE_PATH):
        with open(CACHE_PATH, "r", encoding="utf-8") as f:
            en_to_ru_cache = json.load(f)
    else:
        en_to_ru_cache = {}

    need_work = []
    unique_texts = {}
    parsed_meta = {}

    kept_clean = 0
    for pkg_id, pkg_data in upstream.items():
        existing_ovr = overrides.get(pkg_id, {}).get("description_ru", "")
        if existing_ovr and is_clean_russian(existing_ovr):
            kept_clean += 1
            continue

        raw_en = (pkg_data.get("description") or "").strip()
        if not raw_en:
            overrides[pkg_id] = {
                "description_ru": empty_description_ru(pkg_id, pkg_data),
                "source_en": "",
            }
            continue

        clean_en, urls = strip_and_extract(raw_en)
        parsed_meta[pkg_id] = (raw_en, clean_en, urls)
        if not clean_en:
            overrides[pkg_id] = {
                "description_ru": empty_description_ru(pkg_id, pkg_data)
                + (("\n\nСсылки:\n" + "\n".join(urls[:3])) if urls else ""),
                "source_en": raw_en,
            }
            continue

        if clean_en not in en_to_ru_cache:
            unique_texts[clean_en] = clean_en
        need_work.append(pkg_id)

    print(
        f"Kept {kept_clean} clean overrides; need translate {len(need_work)} packages "
        f"({len(unique_texts)} unique texts missing from cache)"
    )

    if unique_texts:
        all_items = [(txt, txt) for txt in unique_texts]
        batches = []
        cur = []
        cur_chars = 0
        for item in all_items:
            if cur and (len(cur) >= 18 or cur_chars + len(item[1]) > 2400):
                batches.append(cur)
                cur = []
                cur_chars = 0
            cur.append(item)
            cur_chars += len(item[1])
        if cur:
            batches.append(cur)

        print(f"Translating {len(all_items)} unique strings in {len(batches)} batches...")
        done_batches = 0
        with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
            futures = [pool.submit(translate_batch, b) for b in batches]
            for fut in concurrent.futures.as_completed(futures):
                res = fut.result()
                en_to_ru_cache.update(res)
                done_batches += 1
                if done_batches % 25 == 0 or done_batches == len(batches):
                    print(f"  progress: {done_batches}/{len(batches)} batches ({len(en_to_ru_cache)} cached)")

        with open(CACHE_PATH, "w", encoding="utf-8") as f:
            json.dump(en_to_ru_cache, f, indent=2, ensure_ascii=False)

    # Apply translations to overrides
    still_missing = 0
    for pkg_id in need_work:
        raw_en, clean_en, urls = parsed_meta[pkg_id]
        tr = en_to_ru_cache.get(clean_en, "")
        if tr:
            overrides[pkg_id] = {
                "description_ru": make_ru_entry(pkg_id, upstream[pkg_id], tr, urls),
                "source_en": raw_en,
            }
        else:
            still_missing += 1

    with open(OVERRIDES_PATH, "w", encoding="utf-8") as f:
        json.dump(overrides, f, indent=2, ensure_ascii=False)

    print(f"Done! overrides={len(overrides)}, still_missing={still_missing}")


if __name__ == "__main__":
    main()
