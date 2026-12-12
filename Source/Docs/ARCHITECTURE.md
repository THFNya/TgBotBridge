# Архитектура

## Компоненты

```
TgBotBridge.exe (Rust/egui)
 ├─ менеджер процессов
 │   ├─ python.exe -m proxy.tg_ws_proxy   (tg-ws-proxy, MTProto-выход)
 │   └─ python.exe -c "... app.main ..."  (botproxybridge, HTTP Bot API)
 └─ updater (GitHub API, только tg-ws-proxy)
```

Запускаются только два Python-процесса: MTProto-прокси и Bot API-шлюз.
Никаких SOCKS/HTTP-прокси и фильтров трафика нет — они не нужны для этой задачи.

## Поток данных

```
Home Assistant / бот
        │  HTTP Bot API
        ▼
botproxybridge (aiohttp)
        │  Telethon, MTProto + secret
        ▼
tg-ws-proxy (127.0.0.1:1443)
        │  WebSocket / Cloudflare
        ▼
Telegram
```

### Почему так

- Home Assistant и большинство ботов работают по HTTP Bot API
  (`https://api.telegram.org/bot<TOKEN>/...`).
- tg-ws-proxy — это MTProto-прокси: он принимает MTProto-подключение с secret
  и умеет говорить только с дата-центрами Telegram.
- `botproxybridge` — прослойка: принимает HTTP Bot API и выполняет методы через
  Telethon, который подключается к tg-ws-proxy по MTProto.

## Bot API-шлюз

Источник: `Tools/src/thirdparty/botproxybridge`, запускается из
`components.zip` → `%LOCALAPPDATA%\TgBotBridge\runtime\components\botbridge\app`.

Параметры процесса задаются переменными окружения:

| Переменная | Значение |
|---|---|
| `TELEGRAM_API_ID` | api_id с my.telegram.org |
| `TELEGRAM_API_HASH` | api_hash |
| `ALLOWED_BOT_TOKENS` | список разрешённых токенов |
| `MTPROXY_HOST` | хост tg-ws-proxy (`127.0.0.1`) |
| `MTPROXY_PORT` | порт tg-ws-proxy (`1443`) |
| `MTPROXY_SECRET` | secret tg-ws-proxy |
| `LISTEN_HOST` | адрес HTTP-шлюза |
| `LISTEN_PORT` | порт HTTP-шлюза (`8096`) |
| `DATA_DIR` | сессии/файлы Telethon |

Telethon использует `ConnectionTcpMTProxyRandomizedIntermediate` и
`proxy=(MTPROXY_HOST, MTPROXY_PORT, MTPROXY_SECRET)`. Это подтверждено логом
tg-ws-proxy: `DC2 -> WS pool hit` при запросе `getMe`.

## tg-ws-proxy

- Исходники: `components.zip` → `%LOCALAPPDATA%\TgBotBridge\runtime\components\tgws\app\proxy`, `utils`.
- Python: `%LOCALAPPDATA%\TgBotBridge\runtime\components\tgws\python`.
- Запуск: `python.exe -m proxy.tg_ws_proxy --host .. --port .. --secret ..`.
- Слушает `127.0.0.1:1443` по умолчанию.
- Настройки: DC:IP, Cloudflare fallback, HTTP/2, fake TLS, буфер, пул WS.
- Обновляется автоматически из GitHub Releases (архив исходников тега,
  замена `proxy/` и `utils/`).
- Архив скачивается во временный `%LOCALAPPDATA%\TgBotBridge\runtime\update-tmp`;
  итоговые файлы заменяются в runtime, временный каталог удаляется.

## Менеджер процессов

- Запускает tg-ws-proxy и, если включён, botbridge.
- Job Object с `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: при завершении GUI дочерние
  процессы завершаются.
- Автоперезапуск упавших компонентов (настройка).
- Обновление tg-ws-proxy: остановка → скачивание → замена → запуск.
- Если Bot API-шлюз включён, но не настроен (нет API ID/hash/токена), он не
  запускается, а в интерфейсе показывается предупреждение.

## Окно и трей

Обычное окно Windows: приложение не устанавливает `HWND_TOPMOST` и не
закрепляется поверх других окон. Оно сворачивается, уходит в фон и
восстанавливается с панели задач.

В трее всегда есть иконка:

- двойной клик — показать/скрыть окно;
- правая кнопка — меню («Восстановить/свернуть окно», «Показать настройки»,
  «Остановить службы», «Выход»);
- «При закрытии крестиком оставлять в трее» скрывает окно, не завершая процессы;
- «При запуске открывать только в трее» создаёт окно скрытым.

Скрытие выполняет отдельный watchdog-поток трея, поэтому оно работает даже
когда окно не перерисовывается.

## UAC

- Манифест `requireAdministrator` — один запрос UAC при обычном запуске.
- Автозапуск: задача планировщика `TgBotBridge` с `/RL HIGHEST` и триггером
  `ONLOGON`; при входе в Windows UAC не запрашивается.

## Ограничения

- UDP не используется: Bot API работает по HTTP, Telethon — по TCP MTProto.
- Веб-версия Telegram и произвольные HTTPS-сайты не проксируются.
- Сложные/редкие методы Bot API могут требовать доработки `app/methods.py`.
- Приложение не является VPN.
