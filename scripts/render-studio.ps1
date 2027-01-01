# Rebuild the local, self-contained gallery with the desktop client's offline fixtures.
# .\build-windows.ps1 -Preview
# .\scripts\render-studio.ps1
param([switch]$UseExistingFrames)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root 'dist'
$preview = Join-Path ([IO.Path]::GetPathRoot($root)) 'xcord-build\release\examples\profile_preview.exe'
$manifest = Get-Content -LiteralPath (Join-Path $root 'apps\desktop\Cargo.toml') -Raw
$version = [regex]::Match($manifest, '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"').Groups[1].Value
if (!$version) { throw 'Missing desktop version' }
$prefix = $version.Replace('.', '')
New-Item -ItemType Directory -Force -Path $dist | Out-Null
if (!$UseExistingFrames) {
    if (!(Test-Path -LiteralPath $preview)) { throw 'Run build-windows.ps1 -Preview first' }
    Copy-Item -LiteralPath $preview -Destination (Join-Path $dist 'X-Cord-Playground.exe') -Force
}

$frames = @(
    # These first five views use the same scene and viewport for the comparison slider.
    @('orbit', 'Панель слева', 'Инструменты и переписка рядом. Все пять макетов показаны на «Витраже» с включёнными анимациями.', '#8af0ff,#806be3,#293e94', '--deck=1 --collection=13 --workspace=3 --width=1440 --height=860'),
    @('flow-chat', 'Диалог', 'Ответы собеседника слева, свои сообщения справа. В широком окне переписка остаётся по центру.', '#65caed,#8267dd,#394587', '--deck=2 --collection=13 --workspace=3 --width=1440 --height=860'),
    @('tabs', 'Вкладки', 'Открытые беседы собраны над перепиской. Нажмите «Диалоги» в клиенте, чтобы вернуть список.', '#9384f9,#517bc7,#324186', '--deck=3 --collection=13 --workspace=3 --width=1440 --height=860'),
    @('journal', 'Журнал', 'Список чатов справа. Записи занимают всю ширину ленты.', '#5bd0df,#687ef4,#425198', '--deck=4 --collection=13 --workspace=3 --width=1440 --height=860'),
    @('theme-layout', 'Как в теме', 'Тема задаёт положение панели и внешний вид сообщений. В «Витраже» навигация находится снизу.', '#aa93ff,#637ede,#18335e', '--deck=0 --collection=13 --workspace=3 --width=1440 --height=860'),
    @('typing', 'Искры при наборе', 'Кадр из чата во время набора текста. Эффект можно изменить в студии.', '#adf9ff,#ae77ff,#ff83cf', '--fx-shot --workspace=3 --collection=14 --width=1440 --height=860'),
    @('intro', 'Заставка', 'Эмблема X-Cord при запуске клиента.', '#71eaf5,#537df0,#b876fe', '--intro-shot --workspace=3 --collection=10 --width=1440 --height=860'),
    @('controls', 'Расположение чатов', 'В студии выберите макет по миниатюре. Для настройки значков откройте «Настроить» → «Кнопки».', '#78e1dd,#7e88f9,#cd92ff', '--controls --studio --workspace=3 --collection=14 --width=1440 --height=860'),
    @('icon-settings', 'Набор значков', 'X-Cord, Bootstrap, Классика и Lucide. Внешний вид значков можно менять отдельно от макета.', '#ab96ff,#7677cb,#9887cb', '--icon-settings --studio --workspace=3 --collection=13 --width=1440 --height=910'),
    @('fluid-close', 'Действия в чате', 'Панель действий появляется при наведении курсора на сообщение.', '#ffbc87,#cf7deb,#7770f8', '--workspace=3 --collection=14 --active-call --toolbar-hover=normal --width=1440 --height=860'),
    @('share', 'Показ экрана', 'Выбор источника демонстрации во время разговора. Сравните с тем же окном в светлой теме.', '#7ce8ff,#6470ff,#b270fc', '--share-preview --active-call --workspace=3 --collection=10 --width=1440 --height=860'),
    @('share-light', 'Светлый показ', 'Панель демонстрации экрана в светлой теме «Фарфор».', '#e2f5ff,#85afe0,#ffbf88', '--share-preview --active-call --workspace=3 --collection=5 --width=1440 --height=860'),
    @('soundpad', 'Саундпад', 'Панель звуков в звонке. Здесь можно выбрать свой файл и изменить громкость.', '#ffb284,#ec6288,#8b60ff', '--soundpad --workspace=3 --collection=10 --width=1440 --height=860 --active-call'),
    @('mio', 'Мио', 'Помощница в теме «Оптика». Мио может прочитать вслух сообщения из открытого личного диалога.', '#8bf5ff,#8057fd,#f092ff', '--mio --gesture --workspace=3 --collection=14 --width=1440 --height=860'),
    @('mio-voice', 'Образ и голос', 'Выберите образ Мио, настройте громкость и темп речи. Кнопка «Голос Мио» воспроизводит приветствие, если оно доступно.', '#ffcf80,#f6757e,#812349', '--mio-settings --workspace=3 --collection=11 --width=1440 --height=860'),
    @('mio-small', 'Мио в узком окне', 'В компактном окне помощница появляется поверх чата.', '#ffdb95,#fb7c2d,#9c3421', '--mio --workspace=3 --collection=15 --width=860 --height=720'),
    @('cassiopeia', 'Эквалайзер', 'Световые столбики образуют три объёмные волны. Внизу видны их отражения.', '#32f4ff,#4d39ed,#ff47ad,#090720', '--width=1440 --height=860 --workspace=3 --collection=10'),
    @('kyoto', 'Плиссе', 'На сливовом фоне переливаются широкие ленты ткани с золотистой строчкой.', '#ffce82,#ff7573,#9e275e,#190b26', '--width=1440 --height=860 --workspace=3 --collection=11'),
    @('fjord', 'Контур', 'Снег поверх тонких бирюзовых линий. Световые точки скользят вдоль изгибов.', '#19f7c7,#238bff,#041726', '--width=1440 --height=860 --workspace=3 --collection=12'),
    @('lagoon', 'Витраж', 'Бирюзовые и ультрамариновые грани преломляют свет, на стыках появляются радужные блики.', '#19e9dd,#223afa,#ad83ff,#040d32', '--width=1440 --height=860 --workspace=3 --collection=13'),
    @('express', 'Оптика', 'Фиолетовая лента из стекла, снег и светящиеся следы комет. Сравните этот кадр с чатом, в котором открыта Мио.', '#a8f4ff,#916aff,#cf88ff,#42228c', '--width=1440 --height=860 --workspace=3 --collection=14'),
    @('teahouse', 'Резонанс', 'Блики на оранжевом металле и яркие следы комет.', '#ffe0ac,#ff8e31,#df471a,#552623', '--width=1440 --height=860 --workspace=3 --collection=15'),
    @('tokyo', 'Глитч', 'Цветовые сдвиги и контрастные цифровые помехи в тёмной теме.', '#111544,#3465ea,#f03247', '--active-call --width=1440 --height=860 --workspace=3 --collection=4'),
    @('glass', 'Призма', 'Liquid Glass, радужные блики и полупрозрачные сообщения.', '#79f6fc,#7c51ff,#ffad58', '--active-call --width=1440 --height=860 --workspace=3 --collection=6'),
    @('spectrum', 'Спектр', 'Цветные волны и нижняя панель. Направление и скорость можно менять.', '#53e9ec,#7540fc,#ff51ab', '--active-call --width=1440 --height=860 --workspace=3 --collection=7'),
    @('capri', 'Фарфор', 'Светлое оформление с раздельным выравниванием сообщений.', '#ddf8ff,#6699cc,#ffcb93', '--active-call --width=1440 --height=860 --workspace=3 --collection=5'),
    @('arcade', 'Аркада', 'Синтвейв, сетка в перспективе и компактные сообщения.', '#5025ad,#fc3690,#ffbe48', '--active-call --width=1440 --height=860 --workspace=3 --collection=8'),
    @('pastel', 'Зефир', 'Пастельный фон с движущимися пузырьками и цветными облаками сообщений.', '#ffa982,#f7bcda,#aea4ff', '--width=1440 --height=860 --workspace=3 --collection=9'),
    @('aurora', 'Карбон', 'Тёмная графитовая фактура с холодными бликами.', '#121821,#33445a,#92aacc', '--active-call --width=1440 --height=860 --workspace=3 --collection=2'),
    @('harbor', 'Постер', 'Яркие цветовые акценты на контрастном графическом фоне.', '#241840,#f55f57,#ffc780', '--active-call --width=1440 --height=860 --workspace=3 --collection=1'),
    @('reading', 'Бумага', 'Спокойный фон для чтения длинных переписок.', '#b7bac8,#f1e7db,#828fc7', '--width=1440 --height=860 --workspace=3 --collection=3'),
    @('studio', 'Коллекция', 'Пятнадцать готовых образов и три слота для собственных сочетаний.', '#7ce2ed,#7151f1', '--active-call --width=1440 --height=860 --workspace=3 --collection=6 --studio --show-collection'),
    @('canvas', 'Сцена', 'Выберите фон, включите снежинки и кометы, отрегулируйте скорость движения.', '#342b9e,#ea4671', '--active-call --width=1440 --height=860 --workspace=3 --collection=4 --studio --scenes'),
    @('flow', 'Переливы', 'Четыре цвета градиента и отдельные ползунки для кромки, заливки и прозрачности.', '#21cfcc,#8f6dfb,#fa8b87', '--width=1050 --height=900 --workspace=3 --collection=7 --studio --scenes --scroll=2050'),
    @('frost', 'Стекло', 'Регулировка плотности материала и выбор готовой палитры.', '#b9d1ff,#8179ee', '--width=1050 --height=900 --workspace=3 --collection=6 --studio --scenes --scroll=1620'),
    @('effects', 'Эффекты', 'Настройка эмблемы, входящих сообщений и искр при наборе.', '#472397,#d88bff', '--active-call --width=1440 --height=860 --workspace=3 --collection=6 --studio --effects'),
    @('welcome', 'Первый запуск', 'Выбор оформления при первом запуске клиента.', '#322369,#99c1ff', '--active-call --width=1440 --height=860 --workspace=3 --collection=6 --welcome'),
    @('narrow', 'Узкое окно', 'Панель с инструментами в окне шириной 860 пикселей.', '#24c9de,#cf59dd', '--width=860 --height=690 --workspace=3 --collection=7'),
    @('no-call', 'Без звонка', 'Тема «Глитч» на всю высоту чата.', '#232679,#ee465f', '--width=1440 --height=860 --workspace=3 --collection=4'),
    @('light-glass', 'Светлое стекло', 'Светлые панели и полупрозрачные сообщения в теме «Призма».', '#7ce6fa,#f1d8ff', '--active-call --width=1440 --height=860 --workspace=4 --scene=6 --light'),
    @('drafts', 'Черновики', 'Фильтр оставляет на экране диалоги с неотправленным текстом.', '#4873ff,#afc3ff', '--active-call --width=1440 --height=860 --workspace=3 --deck=0 --collection=6 --click=254,193')
)

function Get-StudioImageUri([string]$Path) {
    return 'data:image/png;base64,' + [Convert]::ToBase64String([IO.File]::ReadAllBytes($Path))
}

$items = foreach ($frame in $frames) {
    $id, $title, $note, $chip, $options = $frame
    $filename = "$prefix-$id.png"
    $path = Join-Path $dist $filename
    if (!$UseExistingFrames) {
        $flags = "--demo --page=dm-intro --nova --busy-chat --animations $options --measure-ui --output=dist/$filename"
        $process = Start-Process -FilePath $preview -ArgumentList $flags -WorkingDirectory $root -WindowStyle Hidden -PassThru -Wait
        if ($process.ExitCode -ne 0) { throw "Preview failed for $id" }
    }
    # Keep one array per scene. No network resources or user data go into the gallery.
    ConvertTo-Json -InputObject @($title, $note, $chip, (Get-StudioImageUri $path), $id) -Compress
}

# Render only the built-in greeting. The voice sample is optional on systems
# without a Russian SAPI voice. Audio goes to a file, never to the speakers.
$voiceData = ''
$wav = Join-Path $dist "$prefix-mio.wav"
try {
    $speaker = New-Object -ComObject SAPI.SpVoice
    $voices = $speaker.GetVoices('Language=419')
    if ($voices.Count -gt 0) {
        $speaker.Voice = $voices.Item(0)
        $speaker.Volume = 72
        $speaker.Rate = 0
        $source = Get-Content -LiteralPath (Join-Path $root 'crates\ui\src\companion.rs') -Encoding UTF8 -Raw
        $hello = [regex]::Match($source,'const HELLO: &str =\s*"([^"]+)"').Groups[1].Value
        if (!$hello) { throw 'Greeting not found' }
        $stream = New-Object -ComObject SAPI.SpFileStream
        $stream.Open($wav, 3, $false)
        try {
            $speaker.AudioOutputStream = $stream
            [void]$speaker.Speak('<pitch absmiddle="2"/>', 40)
            [void]$speaker.Speak($hello, 16)
        } finally { $stream.Close() }
        $voiceData = 'data:audio/wav;base64,' + [Convert]::ToBase64String([IO.File]::ReadAllBytes($wav))
    }
} catch { Write-Warning "Gallery voice unavailable. $_" }
$template = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'studio-gallery.html.in') -Raw -Encoding UTF8
$icon = Get-StudioImageUri (Join-Path $root 'assets\xcord\icon.png')
$motionData = ''
$clip = Join-Path $dist "$prefix-motion.mp4"
if (Test-Path -LiteralPath $clip) {
    $motionData = 'data:video/mp4;base64,' + [Convert]::ToBase64String([IO.File]::ReadAllBytes($clip))
}
$html = $template.Replace('MOTION_SAMPLE', $motionData).Replace('VERSION', $version).Replace('MARK', $icon).Replace('VOICE_SAMPLE', $voiceData).Replace('=DATA;', '=[' + ($items -join ',') + '];')
$output = Join-Path $dist "$prefix-gallery.html"
[IO.File]::WriteAllText($output, $html, [Text.UTF8Encoding]::new($false))
Write-Host "Created $output"
