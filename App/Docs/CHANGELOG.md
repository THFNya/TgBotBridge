# Журнал изменений

## 1.1.0 — 2026-12-22

- Автоматическое обновление самого TgBotBridge из ZIP-архива последнего
  GitHub-релиза (с сохранением `data/` и перезапуском приложения).
- `getChat` дополнен обязательными полями `ChatFullInfo` для
  python-telegram-bot 22.x (`accent_color_id`, `max_reaction_count`,
  `accepted_gift_types`).
- Исправлен разбор ответов `sendMessage`, `editMessageText`, `sendDocument`,
  `sendPhoto`: в объекте `chat` теперь есть обязательное поле `type`,
  благодаря чему Home Assistant снова получает `message_id`.
- Подписи к вложениям в `getUpdates` теперь передаются в `caption`.
- ID обычных групп в `getUpdates` нормализованы к отрицательному формату Bot API.

## 1.0.0 — 2026-12-12

Первый публичный релиз.

- HTTP Bot API → MTProto через Telethon и tg-ws-proxy.
- Поддержка Home Assistant, aiogram и python-telegram-bot.
- Настройка API ID/hash и токенов ботов.
- Трей, автозапуск, автопроверка обновлений tg-ws-proxy.
- Компактная сборка с `components.zip`.
