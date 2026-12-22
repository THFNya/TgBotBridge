# Компоненты и лицензии

## TgBotBridge (это приложение)

- Rust + egui, версия 1.1.0.
- Назначение: GUI, менеджер процессов, автообновление приложения и tg-ws-proxy, автозапуск.
- Лицензия: MIT.
- Исходники: `Tools/src/app`.

## tg-ws-proxy

- Версия: **1.12.0**.
- Репозиторий: https://github.com/Flowseal/tg-ws-proxy
- Лицензия: **MIT**.
- Назначение: MTProto-прокси через WebSocket/Cloudflare.
- В сборке: `components.zip` → `%LOCALAPPDATA%\TgBotBridge\runtime\components\tgws\app\proxy`, `utils`.
- Обновление: GitHub Releases, архив исходников тега; замена `proxy/`, `utils/`.

## botproxybridge

- Версия: **1.0.0**.
- Репозиторий: https://github.com/argentezzy/botproxybridge
- Лицензия: **MIT**.
- Назначение: локальный HTTP Bot API → Telethon → MTProto.
- В сборке: `components.zip` → `%LOCALAPPDATA%\TgBotBridge\runtime\components\botbridge\app`.
- Зависимости Python: Telethon, aiohttp, python-dotenv, pyaes, rsa, pyasn1
  и зависимости aiohttp.
- Обновление: вручную (не входит в автообновление).

## Python

- CPython **3.12.10 embeddable** (PSF License).
- Расположение: `%LOCALAPPDATA%\TgBotBridge\runtime\components\tgws\python` (из `components.zip`).
- Пакеты в `Lib/site-packages`.

## Зависимости tg-ws-proxy

`httpx 0.28.1`, `httpcore 1.0.9`, `h11 0.16.0`, `h2 4.4.1`, `hpack 4.2.0`,
`hyperframe 6.1.0`, `anyio 4.16.0`, `sniffio 1.3.1`, `idna 3.21`,
`certifi 2026.11.20`, `cryptography 46.0.5`, `cffi 2.1.1`, `pycparser 3.12`.

## Зависимости botbridge

`telethon 1.40.0`, `aiohttp 3.11.18`, `python-dotenv 1.0.1`,
`pyaes 1.6.1`, `rsa 4.9.1`, `pyasn1 0.6.5`, `aiohappyeyeballs 2.7.1`,
`aiosignal 1.4.0`, `attrs 26.1.0`, `frozenlist 1.8.0`, `multidict 7.2.1`,
`yarl 1.25.1`, `propcache 0.5.4`.

## Rust-крейты

`eframe`, `egui`, `serde`, `serde_json`, `rand`, `ureq`, `native-tls`, `zip`,
`windows-sys`.

Полный список — `Tools/src/app/Cargo.lock`.

## Инструменты сборки (не входят в App)

- Rust 1.100.1, rustup;
- winlibs MinGW-w64 GCC 16.2.0;
- PowerShell-скрипты проекта.
