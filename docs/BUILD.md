# Сборка

Версия определяется в Cargo.toml. Все три компонента должны быть от 0 до 99. Закреплённые версии зависимостей находятся в Cargo.lock.

## Windows x64

Для штатной сборки нужны Rust stable с целью x86_64-pc-windows-msvc, MSVC Build Tools, Windows SDK и NSIS 3 с Unicode. В корне репозитория запустите `./build_windows.ps1`. Скрипт выполняет тесты, компилирует оба файла и создаёт `dist/TrafficLimit-Setup-1.0.1.exe`. В MSVC загрузчик WebView2 подключается статически.

## Кросс-сборка

На Linux нужны Rust stable, MinGW-w64 с windres и ar, NSIS 3, а также WebView2Loader.dll из x64 той версии webview2-com-sys, которая указана в Cargo.lock. Укажите путь к ней в WEBVIEW2_LOADER. Запустите `sh tool/build-gnu.sh`. Установщик включает динамический загрузчик. Для запуска приложения требуется установленный WebView2 Runtime.

## Автоматизация

Проверки и сборка для Windows выполняются в Windows installer. Ручной запуск и проверка PR возвращают артефакт. Публикация предусмотрена только для тега вида v1.0.1 с соответствующим именем файла.
