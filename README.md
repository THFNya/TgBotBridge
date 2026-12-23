# TgBotBridge

**HTTP Telegram Bot API → MTProto** для Windows.

Приложение позволяет Telegram-ботам работать там, где прямой доступ к
Telegram закрыт, но есть MTProto-прокси [tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy).
Типовой сценарий — Home Assistant в виртуальной машине: интеграция Telegram Bot
обращается к `api.telegram.org`, а TgBotBridge принимает эти HTTP-запросы и
выполняет их через MTProto.

```
Home Assistant / бот
        │  HTTP Bot API
        ▼
Bot API bridge (Telethon)
        │  MTProto + secret
        ▼
tg-ws-proxy
        │  WebSocket / Cloudflare
        ▼
Telegram
```

## Зачем это нужно

Многие боты и интеграции умеют работать только с HTTPS Bot API
(`https://api.telegram.org`). Сам по себе tg-ws-proxy — MTProto-прокси: он
принимает MTProto-подключение с secret и не может обслуживать произвольный
HTTPS/TLS.

TgBotBridge закрывает этот разрыв: поднимает локальный HTTP Bot API, принимает
запросы от ботов, выполняет методы через Telethon по MTProto и отправляет трафик
в tg-ws-proxy.

## Возможности

- Локальный HTTP Bot API для Home Assistant, aiogram, python-telegram-bot
  и других клиентов Bot API.
- Работа через MTProto и tg-ws-proxy (WebSocket / Cloudflare fallback).
- Поддержка основных методов: `getChat`, `getMe`, `getUpdates`, `sendMessage`,
  `sendPhoto`, `sendDocument`, `editMessageText`, `deleteMessage`,
  `answerCallbackQuery`, `setMyCommands`, `getFile` и другие.
- Настройка `api_id` / `api_hash` и списка разрешённых токенов ботов.
- Смена портов Bot API и tg-ws-proxy прямо в интерфейсе.
- Автоматическая проверка и установка обновлений самого TgBotBridge (из
  ZIP-архива последнего GitHub-релиза) и tg-ws-proxy.
- Автозапуск через Планировщик задач Windows без повторного UAC.
- Иконка в трее: двойной клик — показать/скрыть окно, правая кнопка — меню
  («Показать настройки», «Остановить службы», «Выход»).
- Сворачивание в трей по крестику и запуск сразу в трее.
- Русский и английский интерфейс (переключение в «Настройки → Общие»).
- Тёмная тема, журналы, статистика состояния.
- Компактная сборка: один `components.zip`, runtime распаковывается в
  `%LOCALAPPDATA%` при первом запуске.

## Быстрый старт

1. Запустите `App\TgBotBridge.exe` (Windows 10/11 x64).
2. Откройте **Настройки → Bot API**.
3. Включите шлюз и укажите:
   - `API ID` и `API hash` с https://my.telegram.org/apps;
   - токен бота от @BotFather;
   - при необходимости измените порт (по умолчанию `8096`).
4. Сохраните и перезапустите.
5. В Home Assistant:
   - **«Конечная точка API»** = `http://<IP Windows-хоста>:8096`;
   - **«URL прокси»** = **пусто**.

Проверка:

```powershell
curl http://127.0.0.1:8096/health
curl http://127.0.0.1:8096/bot<TOKEN>/getMe
```

## Что не поддерживается

- **Веб-версия Telegram** (`web.telegram.org`) — это TLS/WebSocket, а не
  Bot API/MTProto. Приложение её не проксирует.
- Произвольный HTTPS-трафик браузера и других приложений.
- Работа без `api_id`/`api_hash`: Telethon не может подключиться только по
  токену бота.

Для веб-версии Telegram нужен обычный HTTP/SOCKS-прокси или VPN с доступом к
`web.telegram.org`, но это другая задача.

## Требования

- Windows 10/11 x64.
- Права администратора при запуске (один UAC) — для управления компонентами
  и автозапуском.
- Собственные `api_id`/`api_hash` с my.telegram.org.
- Токен бота от @BotFather.

## Файлы

```
App/
  TgBotBridge.exe
  components.zip      компоненты одним архивом
  Docs/
  licenses/

Source/
  Tools/src/app/          Rust GUI, менеджер процессов, трей
  Tools/src/tg-ws-proxy/  исходники tg-ws-proxy
  Tools/src/thirdparty/   botproxybridge
  Tools/scripts/          сборка
  Docs/                   документация
```

`App` содержит около 20 МБ и 12 файлов. При первом запуске компоненты из
`components.zip` распаковываются в
`%LOCALAPPDATA%\TgBotBridge\runtime`; дальнейшие запуски используют готовый
runtime. Копирование папки `App` на другой диск остаётся быстрым.

## Документация

- [Руководство пользователя](App/Docs/USER_GUIDE.md)
- [Bot API и Home Assistant](App/Docs/BOT_API.md)
- [Архитектура](App/Docs/ARCHITECTURE.md)
- [Безопасность](App/Docs/SECURITY.md)
- [Сборка из исходников](Source/Docs/BUILD.md)
- [Компоненты и лицензии](App/Docs/COMPONENTS.md)

## Как создавался проект

Приложение спроектировано и реализовано в диалоге с ИИ-ассистентом
**OpenCode / DeepSeek V4.1 Flash**. ИИ подготовил архитектуру, Rust-код GUI и
менеджера процессов, интеграцию с tg-ws-proxy и botproxybridge, скрипты
сборки и большую часть документации. Владелец проекта определял требования,
принимал решения по сценариям использования и проверял работу на реальной
Windows-машине.

Сторонние компоненты не были написаны для этого проекта:

- [tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy) — MTProto-прокси;
- [botproxybridge](https://github.com/argentezzy/botproxybridge) — HTTP Bot API
  через Telethon;
- Python 3.12 embeddable и Python-зависимости.

## Статус

Версия **1.1.1** — английская локализация интерфейса (русский по умолчанию,
переключение в «Настройки → Общие»), исправления совместимости Bot API с
python-telegram-bot 22.x (Home Assistant) и автоматическое обновление
приложения из GitHub Releases. Проверено на Windows: запуск tg-ws-proxy,
Bot API-шлюз, `getChat`/`getUpdates`/`sendMessage`, трей, сворачивание,
автозапуск и компактная сборка. Полный сценарий с конкретным ботом Home
Assistant зависит от его `api_id`/`api_hash` и токена.

## Лицензии

- Код TgBotBridge — MIT (`LICENSE`).
- tg-ws-proxy — MIT (`App/licenses/tg-ws-proxy-LICENSE.txt`).
- botproxybridge — MIT (`App/licenses/botproxybridge-LICENSE.txt`).
- Python — PSF License.
