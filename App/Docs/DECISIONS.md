# Принятые решения

## Только Bot API → MTProto

Задача — дать работать Telegram-ботам (Home Assistant и другим), когда прямой
доступ к Telegram закрыт, а есть MTProto-прокси tg-ws-proxy.

HTTP Bot API и MTProto — разные протоколы. Поэтому используется готовая
прослойка `botproxybridge` на Telethon: она принимает HTTP Bot API и выполняет
методы через MTProto.

Универсальные SOCKS/HTTP-прокси и фильтрация трафика для этой задачи не нужны и
удалены из приложения.

## Почему не проксируется веб-версия Telegram

`web.telegram.org` — это TLS/WebSocket-трафик браузера, а не Bot API/MTProto.
MTProto-прокси не может принять произвольный HTTPS. Для веб-версии нужен
обычный VPN/HTTP-прокси с доступом к веб-серверам Telegram, но это вне задачи
этого приложения.

## Почему tg-ws-proxy

- Уже есть готовый MTProto-выход через WebSocket/Cloudflare.
- Его можно обновлять из официальных релизов.
- Он проверен в связке с Telethon: `DC2 -> WS pool hit`.

## Почему botproxybridge

- Готовая реализация основных методов Bot API поверх Telethon (MIT).
- Поддерживает `getMe`, `getUpdates`, `sendMessage`, `sendPhoto`,
  `sendDocument`, `editMessageText`, `deleteMessage`, `answerCallbackQuery`,
  `setMyCommands`, `getFile` и др.
- Работает с MTProxy: `ConnectionTcpMTProxyRandomizedIntermediate`.
- Не требует запуска официального Telegram Bot API server и api_id/hash
  приложения (но api_id/hash всё равно нужны Telethon).

## Почему встроенный Python

Официальный Windows-релиз tg-ws-proxy — GUI/трей-приложение, а botproxybridge —
Python-проект. Встраивание CPython 3.12 embeddable даёт полный контроль,
headless-запуск и не требует установленного Python на ПК.

## Почему Rust + egui

- Без WebView2, .NET, Electron.
- Низкое потребление памяти.
- Тёмная тема и кастомный интерфейс.
- Один exe для GUI и менеджера процессов.

## Почему Job Object

Дочерние процессы должны завершаться вместе с GUI, даже при аварийном закрытии.
`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` делает это на уровне ОС.

## Почему задача планировщика для автозапуска

Манифест `requireAdministrator` даёт один UAC при обычном запуске. Задача
`TgBotBridge` с `/RL HIGHEST` и `ONLOGON` запускает приложение при входе без
UAC.

## Почему обычное окно

Приложение не должно быть поверх всех окон. Оно не вызывает
`SetWindowPos(HWND_TOPMOST)` и использует стандартное поведение Windows:
сворачивание, фон, восстановление с панели задач.

## Ограничения

- Нужны собственные `api_id`/`api_hash` и токены ботов.
- Поддерживаются не все методы Bot API; сложные могут требовать доработки.
- Нет подписи кода.
- Веб-версия Telegram и произвольный HTTPS не проксируются.
- botproxybridge не обновляется автоматически.
