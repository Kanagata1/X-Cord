<div align="center">

<img src=".github/assets/x-cord-hero.svg" alt="X-Cord — настольный клиент Discord" width="100%">

# X-Cord

**Настольный клиент Discord на Rust**

Сообщения, звонки, темы и расширения в интерфейсе на egui.

[![Rust](https://img.shields.io/badge/Rust-1.100.1-DEA584?style=flat-square&logo=rust&logoColor=white)](rust-toolchain.toml)
[![Windows](https://img.shields.io/badge/Windows-Build-0078D4?style=flat-square&logo=windows&logoColor=white)](#windows)
[![WebAssembly](https://img.shields.io/badge/Extensions-WebAssembly-654FF0?style=flat-square&logo=webassembly&logoColor=white)](#development)
[![GitHub](https://img.shields.io/badge/Source-GitHub-24292F?style=flat-square&logo=github&logoColor=white)](https://github.com/Kanagata1/X-Cord)

**[Возможности](#features) · [Сборка](#windows) · [Архитектура](#architecture) · [Разработка](#development)**

</div>

---

<a name="features"></a>

## Возможности

| | |
| :--- | :--- |
| **Сообщения**<br>Личные сообщения, каналы, ветки, реакции, вложения и поиск. | **Голос и видео**<br>Звонки, голосовые каналы, камера и демонстрация экрана. |
| **Настройка интерфейса**<br>Темы, горячие клавиши, уведомления и выбор аудиоустройств. | **Расширения**<br>Плагины WebAssembly с объявляемыми разрешениями и SDK на Rust. |
| **Локальное хранение**<br>Кеш и настройки с использованием SQLite. | **Локализация**<br>Интерфейс на русском и других языках. |

> X-Cord — неофициальный клиент, не связанный с Discord. Возможности захвата экрана и камеры зависят от ОС и оборудования. Использование стороннего клиента может подпадать под ограничения правил сервиса. Не публикуйте токены, пароли и файлы сессий.

---

<a name="windows"></a>

## Сборка на Windows

Для сборки нужны Git, rustup, Visual Studio 2022 Build Tools с C++ и Windows SDK. Нативные зависимости также используют CMake, Ninja, LLVM/libclang и NASM. Скрипт проверяет локальную папку `.build-tools` для дополнительных инструментов.

### 01 · Клонировать

```powershell
git clone https://github.com/Kanagata1/X-Cord.git
Set-Location X-Cord
```

### 02 · Проверить и собрать

```powershell
.\build-windows.ps1
.\build-windows.ps1 -Release
```

Первая команда проверяет код. Release-сборка создаёт `x-cord.exe` в `xcord-build\release` на том же диске. Запуск из PowerShell

```powershell
& (Join-Path ([IO.Path]::GetPathRoot((Get-Location).Path)) 'xcord-build\release\x-cord.exe')
```

<details>
<summary><b>Создание установщика</b></summary>
<br>

Установите NSIS и убедитесь, что `makensis.exe` доступен в PATH или в `.build-tools\nsis`. После release-сборки выполните

```powershell
.\package-windows.ps1
```

Результат — `dist\X-Cord-Installer.exe`.

</details>

В коде есть платформенные реализации для Linux и macOS. Скрипты упаковки рассчитаны на Windows. Версия Rust закреплена в [rust-toolchain.toml](rust-toolchain.toml).

---

<a name="architecture"></a>

## Архитектура

Rust workspace разделён на компоненты приложения, сетевые протоколы и платформенные функции.

| Компонент | Назначение |
| :--- | :--- |
| [`apps/desktop`](apps/desktop) | Точка входа и интеграция приложения |
| [`crates/model`](crates/model) · [`client-core`](crates/client-core) | Модели данных и состояние клиента |
| [`discord-api`](crates/discord-api) · [`discord-gateway`](crates/discord-gateway) · [`discord-protocol`](crates/discord-protocol) | HTTP API, события Gateway и протокол |
| [`discord-voice`](crates/discord-voice) | Голосовой и видеотранспорт |
| [`ui`](crates/ui) · [`platform`](crates/platform) | Интерфейс и платформенные функции |
| [`local-store`](crates/local-store) · [`session-cache`](crates/session-cache) | Локальное хранение и кеш сессии |
| [`extensions`](extensions) | SDK, плагины, темы и каталог |
| [`vendor`](vendor) | Локальные версии зависимостей с изменениями |

---

<a name="development"></a>

## Разработка

### Проверка расширений

```powershell
python extensions/catalog.py --validate
python extensions/test_catalog.py
python extensions/catalog.py --check
```

Для `--check` нужен локальный Git-коммит, к которому привязан каталог.

<details>
<summary><b>Обновление каталога и SDK</b></summary>
<br>

SDK находится в [`extensions/sdk`](extensions/sdk), плагины — в [`extensions/plugins`](extensions/plugins), примеры — в [`examples/extensions`](examples/extensions).

Для сборки WebAssembly установите целевую платформу

```powershell
rustup target add wasm32-unknown-unknown
```

После отправки изменённых пакетов на GitHub привяжите каталог к полному SHA коммита, заменив `COMMIT_SHA` его значением

```powershell
python extensions/catalog.py --pin COMMIT_SHA --repository Kanagata1/X-Cord
```

</details>

---

<div align="center">

**X-Cord** · [Репозиторий](https://github.com/Kanagata1/X-Cord) · [Сообщить о проблеме](https://github.com/Kanagata1/X-Cord/issues)

[Наверх ↑](#x-cord)

</div>
