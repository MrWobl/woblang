Woblang v0.5.0 (Windows)

1. Run woblang\bin\woblang.exe directly, or add bin\ to PATH.
2. For file association and the .wbl icon, right-click install_windows.ps1
   and run it in PowerShell as Administrator.
   Optional: put woblang.ico into icons\ before installing.
3. Double-click a .wbl file to run it.
4. To undo the association, run uninstall_windows.ps1 as Administrator.

Documentation: docs\LANGUAGE.md (RU), docs\SYNTAX.md (EN)
Examples: examples\*.wbl

On Linux/macOS: build with cargo build --release, then run
bash install_unix.sh from the repository root.
