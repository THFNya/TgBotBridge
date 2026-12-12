# TgBotBridge — публикация на GitHub

В этой папке два независимых каталога:

```
App/        готовая сборка (16 файлов, ~20 МБ)
Source/     исходный код (174 файла, ~2.6 МБ)
LICENSE     MIT для кода приложения
SHA256SUMS.txt  контрольные суммы TgBotBridge.exe и components.zip
.gitignore
```

## Секреты

В `App` **нет** `data/config.json` и журналов. При первом запуске приложение
само создаст `App/data/config.json` со случайным MTProto secret. API ID/hash,
токены ботов и secret никогда не входят в эту папку.

В `Source` нет токенов, API hash, MTProto secret или пользовательских сессий.
Встречающиеся в исходниках сторонних проектов значения вида
`00112233445566778899aabbccddeeff` — это тестовые примеры upstream-проектов,
не рабочие ключи.

## Что заливать

Вариант 1 — один репозиторий:

```powershell
cd G:\TgWs3proxy\Publish
git init
git add .
git commit -m "TgBotBridge 1.0.0"
git remote add origin https://github.com/<USER>/<REPO>.git
git push -u origin main
```

`App/components.zip` — 20 МБ, GitHub принимает файлы до 100 МБ. Для больших
релизов лучше использовать GitHub Releases.

Вариант 2 — только исходники в git, сборка в Releases:

```powershell
cd G:\TgWs3proxy\Publish
git init
git add Source LICENSE .gitignore README.md
git commit -m "TgBotBridge source"
git push -u origin main
```

Затем прикрепите `App/TgBotBridge.exe` и `App/components.zip` (или zip всей
папки `App`) к GitHub Release с тегом, например `v1.0.0`.

## Будущее автообновление приложения

Сейчас приложение проверяет только обновления tg-ws-proxy. Для будущего
самообновления с вашего GitHub можно использовать GitHub Releases:

- тег `vX.Y.Z`;
- ассеты `TgBotBridge.exe`, `components.zip`, `SHA256SUMS`;
- приложение сравнивает текущую версию с `releases/latest` и скачивает
  ассеты в `%LOCALAPPDATA%\TgBotBridge\runtime` / заменяет exe.

## Сборка из Source

Инструкции: `Source/Docs/BUILD.md` и `Source/README.md`.

## Лицензии

- Код TgBotBridge — MIT (`LICENSE`).
- tg-ws-proxy — MIT (`Source/Tools/src/tg-ws-proxy/LICENSE`,
  `App/licenses/tg-ws-proxy-LICENSE.txt`).
- botproxybridge — MIT (`Source/Tools/src/thirdparty/botproxybridge/LICENSE`,
  `App/licenses/botproxybridge-LICENSE.txt`).
- Python — PSF License.
