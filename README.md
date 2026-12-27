# X-Cord

Неофициальный настольный клиент Discord на Rust. Интерфейс построен на egui, сетевой обмен разделён на HTTP API, Gateway и голосовой транспорт.

## Возможности

- Личные сообщения, серверы, каналы, ветки, реакции, вложения и поиск.
- Голосовые каналы и звонки, камера и демонстрация экрана. Доступность захвата и кодеков зависит от ОС и оборудования.
- Настройка внешнего вида, горячих клавиш, уведомлений и аудиоустройств.
- Локальный кеш и хранение настроек в SQLite.
- Темы и плагины WebAssembly с объявляемыми разрешениями.
- Локализация интерфейса, включая русский язык.

Проект не связан с Discord. Использование стороннего клиента может подпадать под ограничения правил сервиса. Не публикуйте токены, пароли и файлы сессий.

## Сборка на Windows

Понадобятся Git, Rust через rustup, Visual Studio 2022 Build Tools с C++ и Windows SDK. Для нативных зависимостей также нужны CMake, Ninja, LLVM/libclang и NASM. Скрипт использует инструменты из `.build-tools`, если они там установлены.

Версия Rust закреплена в `rust-toolchain.toml`. После клонирования из PowerShell

```powershell
git clone https://github.com/Kanagata1/X-Cord.git
Set-Location X-Cord
.\build-windows.ps1
.\build-windows.ps1 -Release
```

Первая команда сборки проверяет код. Release-сборка создаёт `x-cord.exe` в каталоге `xcord-build\release` на том же диске. Запустить его можно так

```powershell
& (Join-Path ([IO.Path]::GetPathRoot((Get-Location).Path)) 'xcord-build\release\x-cord.exe')
```

Для создания установщика нужен NSIS (`makensis.exe` в PATH или в `.build-tools\nsis`). После release-сборки выполните

```powershell
.\package-windows.ps1
```

Установщик появится в `dist\X-Cord-Setup.exe`.

В коде есть платформенные реализации для Linux и macOS. Скрипты упаковки в этом репозитории рассчитаны на Windows.

## Разработка

Основные каталоги

| Путь | Назначение |
| --- | --- |
| `apps/desktop` | Точка входа и интеграция настольного приложения |
| `crates/model`, `crates/client-core` | Модели данных и состояние клиента |
| `crates/discord-api`, `crates/discord-gateway`, `crates/discord-protocol` | HTTP API, события Gateway и протокол |
| `crates/discord-voice` | Голосовой и видеотранспорт |
| `crates/ui`, `crates/platform` | Интерфейс и платформенные функции |
| `crates/local-store`, `crates/session-cache` | Локальное хранение и кеш сессии |
| `extensions` | SDK, плагины, темы и каталог расширений |
| `vendor` | Локальные версии зависимостей с изменениями |

Проверки каталога не требуют сетевого доступа

```powershell
python extensions/catalog.py --validate
python extensions/test_catalog.py
python extensions/catalog.py --check
```

Для `--check` нужен локальный Git-коммит, к которому привязан каталог. После изменения пакетов расширений каталог можно привязать к полному SHA нового коммита, уже отправленного на GitHub

```powershell
python extensions/catalog.py --pin <COMMIT_SHA> --repository Kanagata1/X-Cord
```

SDK находится в `extensions/sdk`. Примеры плагинов лежат в `extensions/plugins`, дополнительные примеры — в `examples/extensions`. Для сборки WebAssembly установите целевую платформу через `rustup target add wasm32-unknown-unknown`.
