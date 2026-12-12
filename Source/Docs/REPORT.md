# Отчёт о работе

## Итог

Собрано Windows-приложение **TgBotBridge** (`App/TgBotBridge.exe`):

- локальный HTTP Bot API-шлюз на Python (botproxybridge + Telethon);
- MTProto-выход через tg-ws-proxy;
- GUI на Rust/egui с тёмной темой;
- автообновление tg-ws-proxy;
- автозапуск через планировщик задач;
- обычное окно без закрепления поверх других.

Приложение решает задачу: Telegram-бот (например, Home Assistant) обращается к
`api.telegram.org`, шлюз принимает HTTP Bot API и выполняет методы через MTProto.
Трафик, который нельзя отправить в MTProto (веб-версия Telegram, браузеры,
произвольный HTTPS), приложение не проксирует.

## Структура

```
App/        готовая сборка
Docs/       документация
Tools/      исходники, toolchain, архивы, скрипты сборки
```

## Ключевые решения

1. **Bot API → Telethon → MTProto.** HTTP Bot API несовместим с MTProto напрямую;
   Telethon выполняет методы Bot API по MTProto.
2. **tg-ws-proxy** — MTProto-выход через WebSocket/Cloudflare.
3. **Один UAC.** Манифест `requireAdministrator`; автозапуск — задача
   планировщика `/RL HIGHEST`.
4. **Job Object** — дочерние процессы завершаются вместе с GUI.
5. **Обычное окно** — без `HWND_TOPMOST`, сворачивается и уходит в фон.

## Проверено

- Приложение запускается, окно не topmost (extended style без `WS_EX_TOPMOST`).
- `components.zip` распаковывается при первом запуске в
  `%LOCALAPPDATA%\TgBotBridge\runtime`; в `App` около 20 файлов вместо ~1250.
- Запускается tg-ws-proxy на `127.0.0.1:1443`.
- Bot API-шлюз запускается на `127.0.0.1:8096`, `/health` → `200`.
- `getMe` с тестовыми (неверными) API ID/hash доходит до Telegram **через
  tg-ws-proxy** (`DC2 -> WS pool hit`) и возвращает ожидаемую ошибку
  `api_id/api_hash combination is invalid`.
- Завершение GUI завершает дочерние процессы.
- Rust-тесты конфигурации: 3/3.
- Сборка release, манифест `requireAdministrator`.

## Не проверено

- Полный обмен с реальным ботом Home Assistant (нужны реальные API ID/hash и
  токен).
- Чистая Windows 10/11 без Python/.NET/WebView2.
- Автозапуск после перезагрузки.
- Долговременная стабильность.
- Подпись exe.

## Запуск

1. `App\TgBotBridge.exe`.
2. Вкладка **Bot API**: включить, указать API ID/hash и токен.
3. Home Assistant: «Конечная точка API» = `http://<IP>:8096`, «URL прокси» = пусто.

## Сборка

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File Tools\scripts\build.ps1 -Release
```
