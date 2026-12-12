# Сборка

## Требования

- Windows 10/11 x64.
- PowerShell 5.1+.
- Локальный Rust `x86_64-pc-windows-gnu` и MinGW-w64 в `Tools/toolchain`.
- Сеть для первой загрузки крейтов/архивов.

Используется:

- Rust 1.100.1 (`stable-x86_64-pc-windows-gnu`);
- winlibs MinGW-w64 GCC 16.2.0 (UCRT, POSIX, SEH);
- Python 3.12.10 embeddable;
- tg-ws-proxy 1.12.0;
- botproxybridge (Telethon + aiohttp).

## Полная сборка

```powershell
cd <путь проекта>
powershell -NoProfile -ExecutionPolicy Bypass -File Tools\scripts\build.ps1 -Release
```

Скрипт:

1. выставляет локальные `RUSTUP_HOME`, `CARGO_HOME`, `PATH`;
2. отключает `default-manifest.o` MinGW, чтобы манифест `requireAdministrator`
   попал в exe (делается один раз);
3. собирает `tgbotbridge.exe`;
4. копирует его в `App\TgBotBridge.exe`;
5. собирает компоненты во временном каталоге и упаковывает их в
   `App/components.zip` (исходники tg-ws-proxy + Python + зависимости +
   botproxybridge);
6. копирует `TgBotBridge.exe`, `components.zip`, документацию и лицензии.
7. копирует документацию.

Запуск:

```powershell
powershell -File Tools\scripts\build.ps1 -Release -Run
```

## Ручная сборка

```powershell
$env:RUSTUP_HOME="<путь проекта>\Tools\toolchain\rustup"
$env:CARGO_HOME="<путь проекта>\Tools\toolchain\cargo"
$env:PATH="$env:CARGO_HOME\bin;<путь проекта>\Tools\toolchain\mingw64\mingw64\bin;$env:PATH"
cd Tools\src\app
cargo build --release
```

Затем:

```powershell
powershell -File Tools\scripts\prepare-app.ps1 -Configuration release
```

## Cargo

`Tools/src/app/.cargo/config.toml`:

```toml
[build]
target = "x86_64-pc-windows-gnu"

[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
ar = "x86_64-w64-mingw32-ar"
rustflags = ["-C", "target-feature=+crt-static"]
```

## Манифест requireAdministrator

MinGW линкует `default-manifest.o` с `asInvoker`. `build.ps1` переименовывает:

```
Tools/toolchain/mingw64/mingw64/x86_64-w64-mingw32/lib/default-manifest.o
-> default-manifest.o.disabled
```

После этого `app.rc` (манифест + иконка + версия) линкуется напрямую через
`cargo:rustc-link-arg`.

## Python-зависимости

В `components.zip` → `components/tgws/python/Lib/site-packages` распаковываются:

- для tg-ws-proxy: `httpx`, `httpcore`, `h11`, `h2`, `hpack`, `hyperframe`,
  `anyio`, `sniffio`, `idna`, `certifi`, `cryptography`, `cffi`, `pycparser`;
- для botbridge: `telethon`, `aiohttp`, `python-dotenv`, `pyaes`, `rsa`,
  `pyasn1`, `aiohappyeyeballs`, `aiosignal`, `attrs`, `frozenlist`, `multidict`,
  `yarl`, `propcache`.

`pyaes` поставляется без wheel — распаковывается из `pyaes-*.tar.gz`.

`python312._pth`:

```
python312.zip
.
Lib\site-packages
..\app
import site
```

## Структура App

```
App/
  TgBotBridge.exe
  components.zip
  Docs/
  licenses/
  data/
```

`components.zip` распаковывается при первом запуске в
`%LOCALAPPDATA%\TgBotBridge\runtime\components`. Это даёт ~20 файлов в `App`
вместо ~1250 и ускоряет копирование папки.

## Проверка

```powershell
& Tools\toolchain\mingw64\mingw64\bin\objdump.exe -p App\TgBotBridge.exe |
  Select-String "DLL Name"
```

Должны быть только системные DLL, без `libgcc_s_seh-1.dll`.

Проверка манифеста:

```powershell
$b=[IO.File]::ReadAllBytes("App\TgBotBridge.exe")
$s=[Text.Encoding]::ASCII.GetString($b)
$s.Contains("requireAdministrator")
```

## Возможные проблемы

- `windres not found` — не выставлен PATH на MinGW; используйте `build.ps1`.
- `asInvoker` в манифесте — не переименован `default-manifest.o`.
- Python не импортирует `telethon` — удалите
  `%LOCALAPPDATA%\TgBotBridge\runtime` и запустите приложение снова (runtime
  распакуется из `components.zip`).
- Шлюз не стартует — смотрите `App/data/logs/botbridge.log`.

## Размер

`App` — около 20 файлов, ~24 МБ (`TgBotBridge.exe` + `components.zip` + docs).
Распакованный runtime в `%LOCALAPPDATA%` — ~55–60 МБ, создаётся один раз при
первом запуске и переиспользуется.
