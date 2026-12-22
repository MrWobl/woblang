# Release archive layout

Архив релиза — это **«папка языка» для пользователя** (без исходников Rust). Исходники живут в репозитории.

Имена архивов (собираются CI по тегу `v*`):
- `woblang-v1.0.0-x86_64-pc-windows-msvc.zip`
- `woblang-v1.0.0-x86_64-unknown-linux-gnu.tar.gz`
- `woblang-v1.0.0-x86_64-apple-darwin.tar.gz`

```text
woblang/                        # <- это и есть "папка самого языка" (пользовательская)
├── bin/
│   ├── wo(.exe)                # короткая команда
│   └── woblang(.exe)           # полная команда
├── icons/
│   └── woblang.ico
├── examples/                   # примеры .wbl
├── docs/                       # LANGUAGE.md, SYNTAX.md
├── syntaxes/                   # подсветка VS Code
├── package.json
├── language-configuration.json
├── install_windows.ps1         # PATH + .wbl association (User по умолчанию)
├── install_unix.sh
├── install_vscode.ps1 / .sh
├── uninstall_windows.ps1
├── README.txt
├── README.md / INSTALL.md / LICENSE
```

Репозиторий (для разработчиков) при этом остаётся отдельным: `src/`, `Cargo.toml`, `tests/`, `bootstrap/`, `.github/`. Пользователю он не нужен.
```

Build and packaging example (PowerShell):

```powershell
cargo build --release
$stage = 'release/stage/woblang'
New-Item -ItemType Directory -Force -Path "$stage/bin", "$stage/icons" | Out-Null
Copy-Item target/release/woblang.exe "$stage/bin/"
Copy-Item target/release/wo.exe "$stage/bin/"
Copy-Item examples "$stage/examples" -Recurse
Copy-Item docs "$stage/docs" -Recurse
Copy-Item install_windows.ps1, uninstall_windows.ps1, install_vscode.ps1, install_vscode.sh, README.txt $stage/
Copy-Item package.json, language-configuration.json $stage/
Copy-Item syntaxes "$stage/syntaxes" -Recurse
Compress-Archive -Path $stage -DestinationPath release/woblang-v1.0.0-windows-x86_64.zip -Force
```

`icons/woblang.ico` is committed to the repository and is copied into the archive.
If it is missing, `install_windows.ps1` still registers `.wbl` and uses the
executable icon as a fallback.
