# Builds a Windows release installer of Meetily from C:\Users\waldo\source\repos\meetily
# and copies the installer (meetily_*_setup.exe) into your Downloads folder.
# Run: powershell -ExecutionPolicy Bypass -File C:\Users\waldo\AppData\Local\meetily-build\build-release.ps1
$ErrorActionPreference = 'Stop'
$repo = 'C:\Users\waldo\source\repos\meetily'
$vs   = 'C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.51.36231'
$ninja = 'C:\Program Files\Microsoft Visual Studio\18\Community\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja'
$sdk  = 'C:\Program Files (x86)\Windows Kits\10'
$env:PATH = "$vs\bin\Hostx64\x64;$ninja;$sdk\bin\10.0.26100.0\x64;C:\Users\waldo\.cargo\bin;C:\Users\waldo\AppData\Local\Programs\cmake-4.4.4\cmake-4.4.4-windows-x86_64\bin;C:\Users\waldo\AppData\Local\Programs\nodejs\node-v26.15.0-win-x64;$env:PATH"
$env:LIB = "$vs\lib\x64;$sdk\Lib\10.0.26100.0\um\x64;$sdk\Lib\10.0.26100.0\ucrt\x64"
$env:INCLUDE = "$vs\include;$sdk\Include\10.0.26100.0\um;$sdk\Include\10.0.26100.0\ucrt;$sdk\Include\10.0.26100.0\shared"
$env:LIBPATH = $env:LIB
$env:LIBCLANG_PATH = 'C:\Users\waldo\AppData\Local\Programs\llvm-18.1.8\bin'
$env:RUSTFLAGS = '-C target-cpu=x86-64-v2'
$env:CMAKE_PROJECT_INCLUDE = (Join-Path $repo '.github\force-portable-ggml.cmake')
$env:CMAKE_GENERATOR = 'Ninja'
$env:CMAKE_DISABLE_FIND_PACKAGE_OpenSSL = 'TRUE'
$overlay = 'C:\Users\waldo\AppData\Local\meetily-build\tauri-release.local.json'

Set-Location $repo
Write-Host '=== [1/3] llama-helper (release) ==='
cargo build -p llama-helper --release
if ($LASTEXITCODE -ne 0) { throw 'llama-helper release build failed' }
Copy-Item target\release\llama-helper.exe frontend\src-tauri\binaries\llama-helper-x86_64-pc-windows-msvc.exe -Force

Write-Host '=== [2/3] tauri release build (NSIS) ==='
Set-Location (Join-Path $repo 'frontend')
pnpm exec tauri build --bundles nsis --config $overlay
if ($LASTEXITCODE -ne 0) { throw 'tauri build failed' }

Write-Host '=== [3/3] copy installer to Downloads ==='
$nsisDir = Join-Path $repo 'target\release\bundle\nsis'
$installer = Get-ChildItem $nsisDir -Filter '*.exe' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $installer) { throw "No installer found in $nsisDir" }
$dest = Join-Path $env:USERPROFILE 'Downloads'
Copy-Item $installer.FullName -Destination $dest -Force
Write-Host "Installer copied to: $dest\$($installer.Name)"
