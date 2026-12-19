Woblang v0.5.0 (Windows)

1. Run scripts:
     woblang\bin\wo.exe run .\script.wbl
     woblang\bin\wo.exe .\script.wbl
   (woblang.exe is the same command with a longer name.)
2. Add bin\ to PATH, or run install_windows.ps1 as Administrator for PATH + .wbl association.
   Optional: put woblang.ico into icons\ before installing.
3. Double-click a .wbl file to run it.
4. To undo the association, run uninstall_windows.ps1 as Administrator.

Documentation: docs\LANGUAGE.md (RU), docs\SYNTAX.md (EN)
Examples: examples\*.wbl

On Linux/macOS: build with cargo build --release, then run
bash install_unix.sh from the repository root.
