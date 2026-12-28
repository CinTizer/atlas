# 🧠 Atlas

**Atlas** — ваш личный ИИ-ассистент: десктопный клиент, мобильное приложение и собственный сервер.  
Общается, помогает с задачами, видит фото, работает с почтой и связывает ПК с телефоном.

<p align="center">
  <a href="https://ctos-1.tail0b8358.ts.net"><b>🌐 Funnel / Скачать</b></a> ·
  <a href="https://github.com/CinTizer/atlas/releases/latest"><b>📦 Релизы</b></a> ·
  <a href="https://github.com/CinTizer/atlas/issues"><b>🐞 Issues</b></a>
</p>

---

## ✨ Возможности

- 💬 **Чат с ИИ** — потоковые ответы (SSE), история диалогов, Markdown.
- 🤖 **Режим агента** — модель может использовать инструменты (файлы, команды, открытие ссылок) с подтверждением опасных действий.
- 🖼️ **Фото / Vision** — отправка изображений с телефона и анализ моделью.
- 🎙️ **Голос** — голосовой ввод.
- 🔗 **Связь ПК ↔ телефон** — сопряжение по 6-значному коду.
- 📋 **Общий буфер обмена** — между устройствами.
- 🖥️ **Удалённые команды** — безопасный relay-команд между сопряжёнными устройствами.
- ✉️ **Почта (десктоп)** — встроенный IMAP/SMTP клиент: введите email + пароль, Atlas сам подберёт серверы/порты и проверит подключение.
- 🔄 **Автообновление (Android)** — проверка версии, скачивание с прогрессом и установка APK.

---

## 📱🖥️ Клиенты

| Компонент | Платформа | Статус |
|---|---|---|
| **Atlas Desktop** | Windows / Linux (Rust + egui) | ✅ активно |
| **Atlas Mobile** | Android (Flutter) | ✅ активно |
| **Atlas Server** | FastAPI + PostgreSQL + Ollama | ✅ активно |

## 📸 Скриншоты

> Скриншоты клиентов будут добавлены в `docs/screenshots/` (desktop/mobile).  
> Пока можно посмотреть живую страницу: https://ctos-1.tail0b8358.ts.net

---

## ⚡ Как это работает (коротко)

1. **Клиент** (Windows/Linux/Android) отправляет сообщение в Atlas API (`/chat/stream`) с Bearer-токеном.
2. **Сервер** (FastAPI) проксирует запрос в **Ollama**, стримит ответ обратно клиенту.
3. История/настройки/файлы живут на сервере; клиенты синхронизируются через API.
4. Для ПК↔телефон используется **pairing** (6-значный код) + общий буфер + relay-команд.

```
[Desktop/Mobile] --HTTPS/SSE--> [FastAPI + PostgreSQL] --HTTP--> [Ollama]
         \________ pairing / clipboard / remote ________/
```

---

## ⬇️ Скачать

Актуальные версии: [`/api/version`](https://ctos-1.tail0b8358.ts.net/api/version)

- **Windows:** `AtlasSetup.exe` (установщик) или `AtlasClient-win64.zip`
- **Linux:** `AtlasClient-linux-x64.tar.gz`
- **Android:** `atlas.apk`

---

## 🚀 Быстрый старт

### Desktop
1. Скачайте и установите/распакуйте Atlas.
2. Укажите `serverUrl` и `apiToken` в `atlas_config.json`.
3. Запустите Atlas.

### Android
1. Установите `atlas.apk`.
2. Введите адрес сервера и токен в настройках.
3. (Опционально) сопрягите с ПК кодом из десктопа.

### Почта (Desktop)
1. Откройте **Почта**.
2. Введите email и пароль (для Gmail/Yandex — пароль приложения).
3. Нажмите **«Подключить автоматически»** — Atlas подберёт IMAP/SMTP и проверит вход.

---

## 🛠️ Сборка

### Windows
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

### Linux
```bash
IMAGE=rust:1-slim-bullseye bash build_linux.sh
```

### Android
```bash
cd mobile
bash build.sh
```

### Server
```bash
cd server
docker compose up -d --build
```

---

## 🔐 Безопасность

- API — HTTPS + Bearer token.
- Опасные действия агента требуют локального подтверждения.
- Удалённые опасные команды не выполняются без подтверждения.
- `/docs` (Swagger) на funnel защищён Basic Auth (логин/пароль задаются в `.env`: `ATLAS_DOCS_USER`, `ATLAS_DOCS_PASSWORD`).
- Не коммитьте реальные токены/`.env`/keystore.

---

## 🧩 Стек

- **Desktop:** Rust, eframe/egui
- **Mobile:** Flutter / Dart
- **Backend:** Python, FastAPI, PostgreSQL, Ollama
- **Infra:** Docker Compose, Tailscale Funnel

---

## ❤️ Статус

Проект активно развивается. Идеи и баг-репорты приветствуются в Issues.
