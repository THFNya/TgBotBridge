# Bot API шлюз (Home Assistant, aiogram, python-telegram-bot)

## Зачем это нужно

Обычные Telegram-боты обращаются не к MTProto-дата-центрам, а к HTTPS-сервису
`https://api.telegram.org/bot<TOKEN>/method`. Home Assistant, aiogram и
python-telegram-bot работают именно так.

MTProto-прокси (tg-ws-proxy) **не является** универсальным HTTP/TLS-прокси:
он принимает MTProto-подключение с secret и умеет говорить только с
MTProto-дата-центрами Telegram. Поэтому запрос `https://api.telegram.org`
нельзя просто «завернуть» в MTProto на уровне TCP — это другой протокол.

Решение: локальный **HTTP Bot API → MTProto** шлюз. Он принимает обычные
HTTP-запросы Bot API и выполняет их через Telethon, а Telethon подключается
к Telegram через tg-ws-proxy (MTProto).

```
Home Assistant / бот
        │ HTTP Bot API (http://windows-host:8096/bot<TOKEN>/...)
        ▼
Bot API bridge (botproxybridge, Python/Telethon)
        │ MTProto + secret
        ▼
tg-ws-proxy (127.0.0.1:1443)
        │ WebSocket / Cloudflare
        ▼
Telegram
```

## Что НЕ покрывается

**Веб-версия Telegram (`web.telegram.org`) через этот шлюз не работает.**
Браузер открывает TLS/WebSocket-соединение к `web.telegram.org` и
`kws*.web.telegram.org`; это не Bot API и не MTProto. Превратить его в MTProto
на уровне шлюза нельзя без MITM-сертификата и переписывания протокола.

Для веб-версии:

- если `web.telegram.org` доступен напрямую — используйте обычный HTTP/SOCKS-прокси
  или VPN;
- если заблокирован — нужен обычный VPN/туннель (WireGuard, Amnezia и т.п.)
  или HTTP/SOCKS-прокси с доступом к `web.telegram.org`, но не MTProto-прокси.

То же относится к любым HTTPS-сайтам Telegram (`telegram.org`,
`api.telegram.org`): они не могут быть завернуты в MTProto как TLS-трафик.

## Настройка

1. Получите `api_id` и `api_hash` на https://my.telegram.org/apps
   (раздел API development tools). Это обязательно для Telethon.
2. Создайте бота у @BotFather и возьмите токен.
3. В приложении откройте вкладку **Bot API**:
   - включите «Включить локальный Bot API шлюз»;
   - адрес `0.0.0.0`, порт `8096`;
   - введите API ID, API hash и токен(ы) ботов (по одному на строку);
   - «Сохранить и перезапустить».
4. Проверьте:
   ```powershell
   curl http://127.0.0.1:8096/health
   curl http://127.0.0.1:8096/bot<TOKEN>/getMe
   ```
5. В Home Assistant в интеграции Telegram Bot:
   - **«Конечная точка API»** = `http://<IP Windows-хоста>:8096`
     (например `http://192.168.1.10:8096`);
   - **«URL прокси»** = оставить пустым.
6. Если Home Assistant в виртуальной машине — откройте порт 8096 в брандмауэре
   Windows и используйте IP хоста, доступный из VM.

Поле «URL прокси» в Home Assistant — это обычный HTTP-прокси для
`api.telegram.org`; оно не подходит, потому что шлюз не является forward-прокси.
Используется именно «Конечная точка API».

## Поддерживаемые методы

Компонент `botproxybridge` реализует основные методы Bot API:

`getMe`, `getUpdates`, `sendMessage`, `editMessageText`, `deleteMessage`,
`answerCallbackQuery`, `setMyCommands`, `sendDocument`, `sendPhoto`, `getFile`
(+ `/file/bot...`), `getChat`, заглушки webhook-методов.

Сложные/редкие методы могут потребовать доработки `app/methods.py`.

## Ограничения

- Нужны собственные `api_id`/`api_hash` (Telethon не может работать только по
  токену бота).
- Токены, API hash и MTProto secret хранятся в `data/config.json` в открытом
  виде; защищайте каталог.
- Один процесс шлюза обслуживает все токены из списка.
- Шлюз слушает HTTP (без TLS). Не открывайте порт 8096 в интернет; используйте
  локальную сеть/VPN.
- Это сторонний компонент `argentezzy/botproxybridge` (MIT), а не официальный
  сервер Telegram Bot API. Поведение отдельных методов может отличаться.
- Обновление tg-ws-proxy не обновляет botproxybridge/Telethon автоматически.

## Диагностика

- `App/data/logs/botbridge.log` — журнал шлюза и Telethon.
- `/health` должен возвращать `{"ok": true, ...}`.
- Ошибка `api_id/api_hash combination is invalid` — неверные API ID/hash.
- Ошибка `Unauthorized` — токен не указан в списке разрешённых.
- Если бот не подключается, проверьте в `tgws.log`, что есть
  `DC... -> WS pool hit` — значит Telethon действительно идёт через
  tg-ws-proxy.
