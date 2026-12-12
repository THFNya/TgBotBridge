# TgBotBridge

## Назначение

Локальный шлюз **Telegram Bot API → MTProto** для случаев, когда:

- бот умеет работать только с `https://api.telegram.org`;
- прямой доступ к Telegram закрыт;
- есть рабочий MTProto-прокси **tg-ws-proxy**.

Типовой сценарий: Home Assistant в виртуальной машине, интеграция Telegram Bot,
исходящий трафик к Telegram разрешён только через MTProto.

## Как это работает

```
Home Assistant / бот
        │ HTTP Bot API
        ▼
Bot API bridge (botproxybridge + Telethon)
        │ MTProto + secret
        ▼
tg-ws-proxy
        │ WebSocket / Cloudflare
        ▼
Telegram
```

1. Бот отправляет HTTP-запрос на локальный адрес шлюза:
   `http://<host>:8096/bot<TOKEN>/getMe`.
2. `botproxybridge` принимает запрос, проверяет токен по списку разрешённых.
3. Telethon подключается к Telegram через `tg-ws-proxy` по MTProto.
4. Telethon выполняет запрос и возвращает JSON в формате Bot API.

## Ограничения

- Приложение проксирует только Bot API-запросы. Веб-версия Telegram
  (`web.telegram.org`), браузеры и произвольные HTTPS-сайты не проксируются.
- Нужны собственные `api_id`/`api_hash` (my.telegram.org) и токен бота.
- Для работы должен быть запущен `tg-ws-proxy` (приложение запускает его само).
- Шлюз слушает HTTP без TLS. Не публикуйте его в интернет.

## Быстрый старт

1. Запустите `App\TgBotBridge.exe`.
2. Вкладка **Bot API**:
   - включите шлюз;
   - `API ID` и `API hash` с https://my.telegram.org/apps;
   - токен бота от @BotFather;
   - сохраните и перезапустите.
3. Проверьте:
   ```powershell
   curl http://127.0.0.1:8096/health
   curl http://127.0.0.1:8096/bot<TOKEN>/getMe
   ```
4. Home Assistant:
   - **«Конечная точка API»** = `http://<IP Windows-хоста>:8096`
   - **«URL прокси»** = пусто

Подробно: [BOT_API.md](BOT_API.md).

## Как создавался проект

Приложение спроектировано и реализовано с помощью ИИ-ассистента
**OpenCode / DeepSeek V4.1 Flash**: архитектура, Rust-код, интеграция
tg-ws-proxy и botproxybridge, скрипты сборки и документация. Владелец проекта
определял требования, принимал решения и проверял работу на Windows.

## Документация

- [ARCHITECTURE.md](ARCHITECTURE.md)
- [USER_GUIDE.md](USER_GUIDE.md)
- [BOT_API.md](BOT_API.md)
- [BUILD.md](BUILD.md)
- [COMPONENTS.md](COMPONENTS.md)
- [SECURITY.md](SECURITY.md)
- [CHANGELOG.md](CHANGELOG.md)
