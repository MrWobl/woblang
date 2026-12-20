Woblang (language folder)

This folder is the ready-to-use Woblang package (no Rust required).

Windows:
  1. Run:  .\install_windows.ps1
     (adds bin\ to User PATH and registers .wbl; no admin needed)
  2. Open a NEW terminal, then:
       wo version
       wo run .\examples\hello.wbl
  Or run directly without install:
       .\bin\wo.exe run .\examples\hello.wbl

Linux/macOS:
  bash install_unix.sh

Docs:    docs\LANGUAGE.md (RU), docs\SYNTAX.md (EN)
Examples: examples\*.wbl
Full guide: INSTALL.md

Source code (for developers): https://github.com/MrWobl/woblang
