# 🚀 Пошаговая инструкция: как опубликовать свой форк на GitHub и выпускать релизы

Эта памятка написана специально для первого знакомства с GitHub.

---

## Шаг 1. Создай форк или новый репозиторий на GitHub

1. Зайди на [github.com](https://github.com) и войди в аккаунт (или зарегистрируйся).
2. Открой оригинальный репозиторий:  
   `https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation`
3. В правом верхнем углу нажми кнопку **Fork** → выбери название (например, `universal-android-debloater-next-generation-ru`) → нажми **Create fork**.  
   *(После этого у тебя появится свой адрес вида `https://github.com/ТВОЙ_НИК/ТВОЙ_РЕПО`.)*

---

## Шаг 2. Привяжи свой GitHub-адрес в коде

1. Открой файл `crates/uad-core/src/utils.rs` и найди строку:
   ```rust
   pub const FORK_GITHUB_REPO: Option<&str> = None;
   ```
   Замени `None` на свой репозиторий:
   ```rust
   pub const FORK_GITHUB_REPO: Option<&str> = Some("ТВОЙ_НИК/ТВОЙ_РЕПО");
   ```
   *(После этого программа при запуске будет подтягивать свежий русский `uad_lists.json` и обновления релизов именно с твоего GitHub.)*

2. В терминале внутри папки `universal-android-debloater-next-generation` переключи адрес `origin` на свой репозиторий и сохрани оригинал как `upstream`:
   ```bash
   git remote rename origin upstream
   git remote add origin https://github.com/ТВОЙ_НИК/ТВОЙ_РЕПО.git
   ```

---

## Шаг 3. Отправь код на свой GitHub (`commit` + `push`)

```bash
git add .
git commit -m "feat: русский перевод интерфейса и базы пакетов"
git push -u origin main --force-with-lease
```
*(Если GitHub попросит авторизоваться, удобнее всего установить **GitHub Desktop** — `https://desktop.github.com` — открыть в нём эту папку и нажать кнопку **Push** в графическом интерфейсе без паролей и токенов в терминале.)*

---

## Шаг 4. Как выпустить релиз (чтобы GitHub сам собрал `.exe` для Windows и сборки для Mac)

1. На твоей странице репозитория на GitHub перейди во вкладку **Actions** и нажми зелёную кнопку **I understand my workflows, go ahead and enable them** (в форках Actions по умолчанию выключены до первого включения).
2. Чтобы выпустить готовую версию с `.exe` и сборками для Mac/Linux, поставь тег версии и отправь его на GitHub:
   ```bash
   git tag v1.3.2
   git push origin v1.3.2
   ```
   *(Тег обязательно должен начинаться с `v` и цифр в формате `vX.Y.Z`, например `v1.3.2`, чтобы сработал `.github/workflows/release.yml`.)*
3. Через 10–15 минут во вкладке **Releases** твоего репозитория автоматически появятся готовые файлы для скачивания под Windows, macOS и Linux!

---

## Шаг 5. Как потом обновлять лист из оригинала `UAD-ng`

1. Запускаешь скрипт синхронизации:
   ```bash
   python3 tools/sync_upstream.py --sync
   ```
2. Смотришь статистику в терминале и файл `translations/todo_translate.json`.
3. Добавляешь красивые русские переводы новых пакетов в `translations/ru_overrides.json` и пересобираешь список:
   ```bash
   python3 tools/sync_upstream.py --build
   ```
4. Делаешь `commit` → `push` (и при желании новый тег `v1.3.3` для сборки нового релиза).
