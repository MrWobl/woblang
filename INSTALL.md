# Установка Woblang v0.5.0

Полный гайд: от готового релиза (без Rust) или из исходников, PATH, ассоциация `.wbl`, подсветка в VS Code и проверка результата.

## 0. Что именно ставится

| Компонент | Зачем | Обязательно? |
|-----------|-------|--------------|
| `wo` / `woblang` | CLI и рантайм: запуск `.wbl`-скриптов и REPL | Да |
| `bin/` + запись в PATH | чтобы вызывать `wo` из любого каталога | Рекомендуется |
| Ассоциация `.wbl` | запуск скрипта двойным кликом в Проводнике | Нет |
| Расширение VS Code | подсветка синтаксиса `.wbl` | Нет |
| ESP32/AI-нативы | уже вшиты в бинарник, отдельно не ставятся | — |

**Важно:** для обычного использования Rust **не нужен**. Пользователь скачивает готовый бинарник из Releases (или ставит его одной командой). Rust нужен только разработчикам, которые собирают Woblang из исходников. Python-прототип в `bootstrap/python/` — только референс, не рантайм.

---

## 1. Требования

- **Обычная установка (без Rust):** Windows x86_64 / Linux x86_64 / macOS x86_64, интернет для скачивания релиза, PowerShell 5.1+ (Windows) или `bash`+`curl` (Linux/macOS).
- **Из исходников (для разработки):** Rust >= 1.85 (edition 2024), `cargo`/`rustc`, Git. Установить: <https://rustup.rs> → `rustup default stable`.
- **Подсветка VS Code:** VS Code 1.80+, `code` в PATH; для сборки VSIX — Node.js с `npx` (есть fallback на копирование файлов без `npx`).
- **AI/LLM функции:** доступ к любому OpenAI-совместимому endpoint или Ollama. Ключ/endpoint настраиваются, захардкоженного провайдера нет.

---

## 2. Быстрая установка без Rust (рекомендуется для пользователей)

### Windows (одна команда)

```powershell
irm https://raw.githubusercontent.com/MrWobl/woblang/main/bootstrap/install.ps1 | iex
```

Скрипт скачает последний релиз из GitHub Releases, распакует в `%LOCALAPPDATA%\Woblang` и добавит `bin\` в User PATH. **Rust не нужен.**

Перезапустите терминал и проверьте:

```powershell
wo version
wo run .\script.wbl
```

### Linux / macOS (одна команда)

```bash
curl -fsSL https://raw.githubusercontent.com/MrWobl/woblang/main/bootstrap/install.sh | bash
```

Скрипт скачает релиз в `~/.local/share/woblang` и сделает симлинки в `~/.local/bin`.

> Примечание: релизные архивы появляются после публикации тега (`v0.5.0` и т.д.) на GitHub Releases. Пока релиза нет — используйте разделы ниже (архив вручную или сборка из исходников).

---

## 3. Установка из готового архива (без Rust)

1. Откройте <https://github.com/MrWobl/woblang/releases> и скачайте архив для вашей системы:
   - Windows: `woblang-vX.Y.Z-x86_64-pc-windows-msvc.zip`
   - Linux: `woblang-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz`
   - macOS (Intel): `woblang-vX.Y.Z-x86_64-apple-darwin.tar.gz`
2. Распакуйте архив — внутри будет папка `woblang/` (это "папка языка": `bin/`, `examples/`, `docs/`, инсталляторы).
3. Установите:

   **Windows (PowerShell):**
   ```powershell
   cd woblang
   .\install_windows.ps1          # User PATH + ассоциация .wbl, без админа
   ```

   **Linux/macOS:**
   ```bash
   cd woblang
   bash install_unix.sh
   ```

4. Перезапустите терминал, проверьте `wo version`.

Можно и без установки — запускать прямо из архива:
```powershell
.\woblang\bin\wo.exe run .\script.wbl
```

---

## 4. Linux / macOS

```bash
git clone https://github.com/MrWobl/woblang.git
cd woblang
cargo build --release
bash install_unix.sh
```

Скрипт копирует `woblang` и `wo` в `~/.local/bin`. Если эта папка ещё не в PATH, добавьте в `~/.bashrc` / `~/.zshrc`:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Затем:

```bash
exec $SHELL -l
wo version
wo run examples/hello.wbl
```

Ручной вариант без скрипта: `sudo cp target/release/wo target/release/woblang /usr/local/bin/`.

---

## 5. Сборка без установки

Если PATH трогать не хотите:

```bash
cargo build --release
./target/release/wo run examples/hello.wbl
./target/release/wo examples/hello.wbl      # короткая форма
```

На Windows: `.\target\release\wo.exe run .\examples\hello.wbl`.

Через Cargo без отдельной сборки:

```bash
cargo run -- run examples/hello.wbl
```

---

## 6. Подсветка в VS Code

В репозитории уже лежит расширение: `package.json`, `language-configuration.json`, `syntaxes/woblang.tmLanguage.json`.

**Автоматически:**

```powershell
.\install_vscode.ps1        # Windows
```

```bash
bash install_vscode.sh      # Linux/macOS
```

Скрипт соберёт VSIX (`npx --yes @vscode/vsce package`) и выполнит
`code --install-extension`, либо скопирует распакованное расширение в
`~/.vscode/extensions/`, если `npx`/`code` недоступны.

**Вручную:**

```bash
npx --yes @vscode/vsce package
code --install-extension woblang-language-0.5.0.vsix --force
```

Проверка и активация:

```powershell
code --list-extensions --show-versions | Select-String woblang
# mrwobl.woblang-language@0.5.0
```

В VS Code: `Ctrl+Shift+P` → `Developer: Reload Window`. Откройте любой `.wbl` — подсветка ключевых слов, строк, чисел, встроенных функций и комментариев.

Если `.wbl` открывается как обычный текст, явно назначьте язык в `settings.json`:

```json
"files.associations": { "*.wbl": "woblang" }
```

---

## 7. Чек-лист проверки установки

```powershell
wo version                        # woblang 0.5.0
where.exe wo                      # ...\woblang\bin\wo.exe
wo run examples\hello.wbl
wo check examples\hello.wbl
wo tokens examples\math.wbl | Select-Object -First 5
wo ast examples\math.wbl | Select-Object -First 5
wo help
```

Для разработчика из исходников:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

---

## 8. Первый скрипт

Создайте `hello.wbl`:

```wbl
* это комментарий
name = "мир"
say "Привет, {name}!"

nums = [3, 1, 2]
say nums |> sort
```

Запуск:

```bash
wo run hello.wbl
```

---

## 9. CLI: все команды

| Команда | Что делает |
|---------|------------|
| `wo` | REPL |
| `wo run <file.wbl> [args...]` | запустить скрипт (аргументы доступны через `args()`) |
| `wo <file.wbl> [args...]` | то же, коротко |
| `wo check <file.wbl>` | только проверка синтаксиса |
| `wo ast <file.wbl>` | дамп AST |
| `wo tokens <file.wbl>` | список токенов с подсветкой |
| `wo help` / `wo version` | помощь / версия |

Старые флаги работают так же: `--check`, `--ast`, `--tokens` / `--lex`, `--help`, `--version`.
`woblang` — полное имя той же команды: `woblang run script.wbl` == `wo run script.wbl`.

---

## 10. Необязательные возможности

### ESP32

`esp32` — локальный симулятор, драйверы и железо не нужны:

```wbl
use esp32
esp32.pin_mode(2, "output")
esp32.digital_write(2, 1)
say esp32.digital_read(2)
```

### AI / LLM

Настройте endpoint, модель и ключ через окружение:

```powershell
$env:WOBLANG_AI_ENDPOINT = "http://127.0.0.1:11434/api/chat"
$env:WOBLANG_AI_MODEL   = "llama3"
# $env:WOBLANG_AI_API_KEY = "sk-..."   # если нужен Bearer-ключ
```

Или прямо в скрипте:

```wbl
answer = ai_chat("ping", { "endpoint": "http://127.0.0.1:11434/api/chat", "model": "llama3" })?
say answer
```

Ошибки сети ловятся мягким `?`: без доступного endpoint скрипт не упадёт.

---

## 11. Устранение неполадок

| Симптом | Решение |
|---------|---------|
| `wo : команда не найдена` | Откройте новый терминал; проверьте `where.exe wo` / `which wo`; перезапустите VS Code; перезапустите инсталлятор |
| `Set-ExecutionPolicy` / «запрещено выполнять скрипты» | `Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass` |
| `cargo: команда не найдена` | Установите Rust с <https://rustup.rs> |
| `wo.exe занят другим процессом` / Access denied | Закройте запущенные `wo`/`woblang`, удалите `target\debug\woblang.exe` и пересоберите; используйте release-бинарник |
| `.wbl` открывается в Блокноте | Повторите `.\install_windows.ps1` (он регистрирует ассоциацию) |
| Нет подсветки | Перезагрузите окно VS Code; проверьте `code --list-extensions`; назначьте `files.associations` (см. §6) |
| `vsce` не собирает VSIX | Проверьте Node.js/npx и сеть; либо используйте fallback-копирование расширения скриптом |

---

## 12. Удаление

**Windows:**

```powershell
.\uninstall_windows.ps1          # User scope по умолчанию
.\uninstall_windows.ps1 -Scope Machine   # если ставили с -Scope Machine (админ)
```

Удаляется запись PATH в выбранной области и ассоциация `.wbl`. Папка с файлами остаётся — удалите её вручную при желании.

**Linux/macOS:**

```bash
rm -f ~/.local/bin/wo ~/.local/bin/woblang
```

**VS Code:**

```bash
code --uninstall-extension mrwobl.woblang-language
```

---

## 13. Документация и исходники

- `README.md` — обзор проекта
- `docs/LANGUAGE.md` — язык, рантайм, CLI (RU)
- `docs/SYNTAX.md` — синтаксис (EN)
- `release/LAYOUT.md` — состав архива
- `examples/*.wbl` — примеры, включая `v05_esp32_ai.wbl`
