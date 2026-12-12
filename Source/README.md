# TgBotBridge — source

Исходный код приложения **TgBotBridge**: HTTP Bot API → MTProto для
Telegram-ботов (Home Assistant, aiogram, python-telegram-bot) через
tg-ws-proxy.

## Состав

```
Docs/                     документация
Tools/
  scripts/                build.ps1, prepare-app.ps1
  src/app/                Rust GUI + менеджер процессов + трей
  src/tg-ws-proxy/        исходники tg-ws-proxy (MIT)
  src/thirdparty/
    botproxybridge/       HTTP Bot API → Telethon (MIT)
  dl/                     сюда кладутся python-embed.zip и wheels (не в git)
  toolchain/              сюда ставится Rust и MinGW (не в git)
  build/                  промежуточная сборка (не в git)
```

## Сборка

Требования:

- Windows 10/11 x64, PowerShell 5.1+;
- Rust `x86_64-pc-windows-gnu` (rustup);
- MinGW-w64 GCC (winlibs, UCRT/POSIX/SEH);
- Python 3.12 embeddable;
- wheel-пакеты зависимостей.

Подробно — [Docs/BUILD.md](Docs/BUILD.md).

Кратко:

1. Положите Rust Cargo Home в `Tools/toolchain/cargo`, rustup home в
   `Tools/toolchain/rustup`, MinGW в `Tools/toolchain/mingw64/mingw64`.
2. Положите `python-embed.zip` и wheel-пакеты в `Tools/dl/`.
3. Запустите:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File Tools\scripts\build.ps1 -Release
   ```
4. Готовая сборка появится в `App/` (создаётся скриптом).

## Лицензии

- Код TgBotBridge — MIT (см. `LICENSE`).
- tg-ws-proxy — MIT, см. `Tools/src/tg-ws-proxy/LICENSE`.
- botproxybridge — MIT, см. `Tools/src/thirdparty/botproxybridge/LICENSE`.
- Python — PSF License.

## Безопасность

В исходниках нет токенов, API hash, MTProto secret или пользовательских
сессий. Все секреты задаются при первом запуске и хранятся в
`App/data/config.json` (не входит в репозиторий).
