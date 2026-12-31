<p align="center">
  <img src="../static/img/zzclawterm.svg" alt="" width="88" height="88">
</p>

<h1 align="center">ZzClawTerm</h1>

<p align="center">Терминал и менеджер удалённых подключений для Windows, macOS и Linux</p>

<p align="center">
  <a href="https://jackfahdin.github.io/en/projects/zzclawterm/">Сайт проекта</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/latest"><strong>Стабильная версия</strong></a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/intro.md">Руководство (англ.)</a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/getting-started/upgrade.md">Обновление и восстановление</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/issues">Сообщить о проблеме</a>
</p>

<p align="center">
  <a href="../../README.md">简体中文</a> · <a href="./README.en.md">English</a> · <a href="./README.zh-TW.md">繁體中文</a> · <a href="./README.ja.md">日本語</a> · <a href="./README.ko.md">한국어</a> · <a href="./README.fr.md">Français</a> · <a href="./README.pt-BR.md">Português (Brasil)</a> · <strong>Русский</strong>
</p>

ZzClawTerm написан на Rust с использованием GPUI. Откройте локальную оболочку и удалённый сервер рядом, редактируйте файлы по SFTP, следите за процессами и контейнерами прямо в сеансе SSH. Здесь же можно подключиться к удалённому рабочему столу или устройству через последовательный порт.

## Загрузка и установка

Выберите пакет для своей ОС и процессора на странице [последней стабильной версии](https://github.com/jackfahdin/ZzClawTerm/releases/latest).

<table>
  <thead>
    <tr><th>Платформа</th><th>Пакет</th><th>Назначение</th></tr>
  </thead>
  <tbody>
    <tr><td rowspan="3" align="center"><strong>Windows</strong></td><td align="center"><code>-setup.exe</code></td><td>Обычная установка</td></tr>
    <tr><td align="center"><code>_portable.zip</code></td><td>Переносная версия без установки</td></tr>
    <tr><td align="center"><code>.msi</code></td><td>Установка для всех пользователей (только стабильные версии)</td></tr>
    <tr><td rowspan="2" align="center"><strong>macOS</strong></td><td align="center"><code>_arm64.dmg</code></td><td>Процессоры Apple серии M</td></tr>
    <tr><td align="center"><code>_x64.dmg</code></td><td>Процессоры Intel</td></tr>
    <tr><td rowspan="3" align="center"><strong>Linux</strong><br><sub>glibc 2.35+</sub></td><td align="center"><code>.deb</code></td><td>Ubuntu 22.04+, Debian 12+</td></tr>
    <tr><td align="center"><code>.rpm</code></td><td>Fedora, openSUSE</td></tr>
    <tr><td align="center"><code>.AppImage</code></td><td>Дайте файлу право на выполнение и запустите его</td></tr>
    <tr><td rowspan="2" align="center"><strong>Linux</strong><br><sub>glibc 2.31</sub></td><td align="center"><code>_glibc231.deb</code></td><td>Для Ubuntu 20.04 и аналогичных систем</td></tr>
    <tr><td align="center"><code>_glibc231.tar.gz</code></td><td>Переносная сборка для старых систем</td></tr>
  </tbody>
</table>

- **Архитектура:** для Windows и Linux выбирайте `x64` на 64-разрядных процессорах Intel и AMD или `arm64` на 64-разрядных процессорах ARM.
- **Windows:** для установки запустите файл `-setup.exe`. Для переносной версии распакуйте `_portable.zip` и запустите `ZzClawTerm.exe`. Данные хранятся рядом с программой в каталоге `data/`.
- **macOS:** откройте `.dmg` и перетащите ZzClawTerm в папку «Программы».
- **Сборка для Linux с glibc 2.31:** выберите файл с пометкой `glibc231`. Для переносной версии после распаковки запустите `./start-zzclawterm.sh`. Эти сборки используют отдельный каталог настроек.

> **Переход с 0.2.x на 0.3.x:** создайте резервную копию настроек и ключей, закройте приложение и установите новую версию вручную. В переносной версии для Windows замените все файлы программы, сохранив каталог `data/`.

## Первое подключение

1. Создайте SSH-подключение. Укажите адрес сервера, порт, имя пользователя и пароль или закрытый ключ. Для разового подключения выберите временный сеанс SSH.
2. Откройте файловый менеджер рядом с терминалом. Для отправки изменений выберите внешний редактор, сохраните файл и проверьте запрос на загрузку.
3. Разделите окно, чтобы сравнить вывод локальной оболочки и удалённого сервера. Сверните окно, чтобы оставить сеансы активными. При закрытии последней рабочей области приложение завершает работу.

## Возможности

- **Подключения:** объединяйте в группы сеансы SSH, Mosh, Eternal Terminal, Telnet, последовательного порта и локальной оболочки. Импортируйте подключения из Xshell, MobaXterm, WindTerm и других клиентов.
- **Передача файлов:** используйте боковую панель SSH, отдельное подключение SFTP, FTP или FTPS. В терминале доступен ZMODEM.
- **Автоматизация:** ищите команды в истории, подсвечивайте ключевые слова и записывайте сеансы. Для повторяющихся задач используйте быстрые команды и макросы, а для реакции на вывод терминала — [ZzClawScript](./en/docusaurus-plugin-content-docs/current/guide/zzclawscript.md).
- **Мониторинг:** сравнивайте загрузку ЦП, память, диски, сеть и доступные показатели GPU/NPU нескольких хостов на общей панели. Управляйте процессами и контейнерами.
- **Сеть и аутентификация:** настраивайте промежуточные узлы, прокси и туннели SSH. Управляйте ключами, отпечатками серверов и одноразовыми паролями TOTP/HOTP.
- **Синхронизация и резервное копирование:** задайте пароль файла при экспорте зашифрованной копии `.zz`. Для синхронизации выбранных данных через WebDAV, S3 или GitHub Gist установите мастер-пароль.
- **ИИ-помощник:** настройте модель для объяснения выделенного вывода, диагностики ошибок и подготовки команд, которые можно проверить перед выполнением.

## Компоненты и X11

SSH, локальная оболочка, последовательные порты и SFTP доступны сразу. Дополнительные компоненты устанавливаются и обновляются в разделе «Плагины». Для установки без доступа к сети импортируйте подписанный ZIP-архив со [страницы выпусков компонентов](https://github.com/jackfahdinfork/zzclawterm-plugins/releases), не распаковывая его.

| Задача | Настройка |
| --- | --- |
| Удалённый рабочий стол | Установите RDP Builtin, VNC или SPICE. В Windows также можно выбрать системный клиент RDP. |
| Android | Установите компонент Android для доступа к оболочке и трансляции экрана или Android MTP для передачи файлов по USB без отладки. |
| Встроенный браузер | В Windows и обычных сборках Linux установите компонент Browser. В macOS используется WKWebView. |
| Перенаправление X11 | Включите перенаправление X11 в подключении SSH и откройте «Настройки → X11». Используйте ZzXsrv в Windows x64, XQuartz в macOS и Xorg или Xwayland в Linux. |

Чтобы проверить обновления приложения на GitHub Releases, выберите «Справка → Проверить обновления». Сборки под управлением пакетного менеджера обновляются через него. Компоненты выпускаются отдельно.

## Сборка из исходного кода

Установите Git, Rust через rustup и [зависимости для вашей платформы](./en/docusaurus-plugin-content-docs/current/development/setup.md). Для Windows потребуются MSVC, Windows SDK и C++ ATL для целевой архитектуры. Версия Rust закреплена в [rust-toolchain.toml](../../rust-toolchain.toml).

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

Исполняемый файл: `target/release/zzclawterm` (в Windows — `zzclawterm.exe`). Для разработки используйте `cargo run --locked -p zzclawterm-app --bin zzclawterm`.

## Происхождение и лицензия

ZzClawTerm основан на [NyaTerm](https://github.com/nyakang/nyaterm) и распространяется по [лицензии Apache 2.0](../../LICENSE).

[Участие в разработке](../../CONTRIBUTING.md) · [Политика безопасности](../../SECURITY.md) · [Сборка пакетов и выпуск версий](../../scripts/release/README.md)
