<div align="center">

<a name="x-cord"></a>
<img src=".github/assets/x-cord-hero.svg" width="100%" alt="X-Cord — неофициальный клиент Discord для Windows">

<br><br>

<a href="https://github.com/Kanagata1/X-Cord/releases/latest/download/X-Cord-Installer.exe"><img src=".github/assets/download-windows.svg" alt="Скачать X-Cord для Windows" width="284"></a>

**[Что нового в 0.7.2](https://github.com/Kanagata1/X-Cord/releases/tag/v0.7.2)** · [Все версии](https://github.com/Kanagata1/X-Cord/releases) · [Сборка](#windows) · [Разработка](#development) · [Обратная связь](https://github.com/Kanagata1/X-Cord/issues)

</div>

## Настройте X-Cord под себя

Откройте **Студию** на боковой панели. Выберите фон, а затем решите, где удобнее держать беседы. Можно оставить список слева, перенести его вправо в режиме «Журнал» или открыть несколько чатов во вкладках.

<table>
<tr>
<td width="50%"><img src="assets/xcord/optic.png" width="100%" alt="Фиолетовые стеклянные ленты на тёмном фоне"><br><b>Оптика</b> · Стекло и холодный свет</td>
<td width="50%"><img src="assets/xcord/ember.png" width="100%" alt="Тёмные волны с медными бликами"><br><b>Резонанс</b> · Металл и тёплые блики</td>
</tr>
</table>

| Раздел | Что можно сделать |
| :--- | :--- |
| **Студия** | Выбрать тему, цвет акцента и форму кнопок. Настроить прозрачность Liquid Glass, добавить кометы, снег или искры при наборе. |
| **Мио** | Попросить помощницу поставить таймер или прочитать сообщение вслух. Чтение доступно только в открытой личной беседе один на один. Для речи нужен русский голос Windows. |
| **Саундпад** | Добавить звуки из файлов, проверить громкость в наушниках и воспроизвести выбранный звук в звонке. |
| **Звонки** | Включить камеру, показать экран и управлять микрофоном с панели звонка. |
| **Уведомления** | Выбрать свой звук для новых сообщений. |

## Установка и обновление

1. Скачайте [X-Cord-Installer.exe](https://github.com/Kanagata1/X-Cord/releases/latest/download/X-Cord-Installer.exe). Контрольная сумма SHA-256 указана в [описании выпуска](https://github.com/Kanagata1/X-Cord/releases/latest).
2. Если X-Cord уже установлен, полностью закройте его через значок в трее.
3. Запустите установщик и нажмите **«Установить»** или **«Обновить»**. При обновлении поверх текущей версии настройки сохраняются.

> X-Cord — независимый проект, не связанный с Discord. Использование стороннего клиента может подпадать под ограничения правил сервиса. Не публикуйте токены, пароли и файлы сессий.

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

Для упаковки нужны .NET Framework 4.8 с компонентами WPF и NSIS. Убедитесь, что `makensis.exe` доступен в PATH или в `.build-tools\nsis`. После release-сборки выполните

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
