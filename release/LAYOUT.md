# Release archive layout

Expected archive name: `woblang-v0.4.0-windows-x86_64.zip`.

```text
woblang/
├── bin/
│   └── woblang.exe         # cargo build --release output
├── icons/
│   └── woblang.ico         # place your .ico here before packaging
├── examples/               # .wbl examples from the repository
├── docs/                   # LANGUAGE.md and SYNTAX.md
├── install_windows.ps1     # PATH + .wbl association (run as Administrator)
├── uninstall_windows.ps1   # rollback the association
├── install_unix.sh         # Linux/macOS helper (optional in this archive)
└── README.txt              # short quick-start instructions
```

Build and packaging example (PowerShell):

```powershell
cargo build --release
$stage = 'release/stage/woblang'
New-Item -ItemType Directory -Force -Path "$stage/bin", "$stage/icons" | Out-Null
Copy-Item target/release/woblang.exe "$stage/bin/"
Copy-Item examples "$stage/examples" -Recurse
Copy-Item docs "$stage/docs" -Recurse
Copy-Item install_windows.ps1, uninstall_windows.ps1, README.txt $stage/
Compress-Archive -Path $stage -DestinationPath release/woblang-v0.4.0-windows-x86_64.zip -Force
```

`woblang.ico` is not committed to the repository; put it into `icons/` before
creating the archive. If it is missing, `install_windows.ps1` still registers
`.wbl` and uses the executable icon as a fallback.
