# Стрим 8: шпаргалка без импровизации

Открыть этот файл на втором экране и идти сверху вниз. Не проектировать задачу
заново во время эфира.

## Что сегодня пишем

```text
rovelle manifest restore <store> <revision> <destination>
```

Результат:

```text
revision → manifest → два blobs → два файла → cmp OK
```

Это последний стрим C-этапа. После него следующий большой этап — Go control
plane.

## Решения уже приняты

Не обсуждать их заново во время реализации:

- CLI-команда: `manifest restore`;
- C API: `rovelle_manifest_restore()`;
- destination должен отсутствовать до запуска;
- restore сам создаёт destination и родительские каталоги файлов;
- абсолютные пути, `\\`, пустые сегменты, `.` и `..` отклоняются;
- для каждого файла вызывается готовый `rovelle_blob_get()`;
- атомарность всего каталога сегодня не делаем;
- лишние файлы существующего каталога не удаляем, потому что существующий
  destination вообще не принимаем.

Единственное подтверждение владельца перед кодом:

> Да, в этом прототипе restore работает только в новый destination.

## 0. До эфира — две минуты

- [ ] Записать десять секунд OBS.
- [ ] Прослушать запись.
- [ ] Открыть `cli/main.c`.
- [ ] Открыть `include/rovelle/manifest.h`.
- [ ] Открыть `src/manifest.c`.
- [ ] Открыть `tests/manifest_verify_smoke.sh`.
- [ ] Открыть этот файл на втором экране.

Сказать:

> Сегодня финал C-этапа. В конце я удалю исходный каталог и восстановлю два
> файла по одному revision ID.

## 1. Показать исходную проблему — до десяти минут

Открыть приложение **Terminal**. Все следующие команды выполнять в одном окне:
переменные сохраняются только в текущей shell-сессии.

Перейти в корень проекта и проверить путь:

```sh
cd /Users/ssshcherbachenko/Rovelle
pwd
```

Ожидается:

```text
/Users/ssshcherbachenko/Rovelle
```

Собрать текущую версию:

```sh
./tools/rbuild
./build/rovelle --version
```

Создать временную площадку и все переменные:

```sh
STREAM08_DIR=$(mktemp -d "${TMPDIR:-/tmp}/rovelle-stream08.XXXXXX")
STORE="$STREAM08_DIR/store"
SOURCE="$STREAM08_DIR/source"
EXPECTED="$STREAM08_DIR/expected"
RESTORED="$STREAM08_DIR/restored"
MANIFEST="$STREAM08_DIR/release.rvl"
printf 'demo directory: %s\n' "$STREAM08_DIR"
```

Создать два исходных файла:

```sh
mkdir -p "$SOURCE/server" "$SOURCE/public"
printf 'console.log("Rovelle stream 8");\n' > "$SOURCE/server/index.js"
printf 'body { color: #7c3aed; }\n' > "$SOURCE/public/style.css"
find "$SOURCE" -type f -print | sort
sed -n '1,20p' "$SOURCE/server/index.js"
sed -n '1,20p' "$SOURCE/public/style.css"
```

Сохранить оба файла в CAS и показать hashes:

```sh
APP_HASH=$(./build/rovelle blob put "$STORE" "$SOURCE/server/index.js")
CSS_HASH=$(./build/rovelle blob put "$STORE" "$SOURCE/public/style.css")
printf 'app hash: %s\ncss hash: %s\n' "$APP_HASH" "$CSS_HASH"
find "$STORE/objects" -type f -print | sort
```

Ожидание: два разных 64-символьных hash и два объекта в CAS.

Создать и показать manifest:

```sh
printf 'ROVELLE-MANIFEST-V1\n%s\tserver/index.js\n%s\tpublic/style.css\n' \
    "$APP_HASH" "$CSS_HASH" > "$MANIFEST"
cat "$MANIFEST"
```

Опубликовать manifest и сохранить revision:

```sh
REVISION=$(./build/rovelle manifest publish "$STORE" "$MANIFEST")
printf 'revision: %s\n' "$REVISION"
find "$STORE/objects" -type f -print | sort
```

Ожидание: напечатан третий hash, а в CAS стало три объекта.

Убрать исходный путь, сохранив эталон для будущего `cmp`:

```sh
mv "$SOURCE" "$EXPECTED"
test ! -e "$SOURCE" && printf 'source directory removed\n'
find "$EXPECTED" -type f -print | sort
```

Сказать:

> Исходного каталога на старом месте больше нет. Для восстановления у Rovelle
> остаются CAS и один revision ID.

Выполнить отсутствующую команду:

```sh
./build/rovelle manifest restore "$STORE" "$REVISION" "$RESTORED"
```

Ожидание: `Unknown command or invalid arguments`. Это правильная демонстрация
исходной точки.

Проверить отсутствие результата:

```sh
test ! -e "$RESTORED" && printf 'restored directory does not exist yet\n'
```

Сказать:

> Все байты уже в CAS. Manifest знает их логические пути. Не хватает одной
> операции, которая превратит revision обратно в каталог.

Не исправлять ничего в терминале дольше двух минут. После воспроизведения сразу
перейти в код.

## Техническое задание функции — держать перед глазами

Сегодня пишется одна публичная функция:

```c
rovelle_status_t rovelle_manifest_restore(
    const char *store_path,
    const char revision[ROVELLE_SHA256_HEX_SIZE],
    const char *destination_path
);
```

Вход:

```text
store + revision + новый destination
```

Результат:

```text
revision
  → проверенный manifest
  → все записи hash<TAB>logical_path
  → проверенные blobs
  → восстановленное дерево destination
```

Обязательное поведение:

- `NULL`, неправильный revision и небезопасный logical path →
  `ROVELLE_INVALID_ARGUMENT`;
- существующий destination → `ROVELLE_CONFLICT`;
- отсутствующий manifest или blob → `ROVELLE_NOT_FOUND`;
- повреждённый manifest-object или blob → `ROVELLE_CORRUPT`;
- ошибка файловой системы → `ROVELLE_IO_ERROR`;
- полный успех → `ROVELLE_OK`;
- manifest получать только через `rovelle_blob_get()`;
- каждую запись разбирать как `hash<TAB>logical_path`;
- отклонять абсолютный path, `\\`, пустые сегменты, `.` и `..`;
- создавать destination и родительские каталоги;
- каждый файл восстанавливать существующим `rovelle_blob_get()`;
- временный manifest закрывать и удалять на всех выходах;
- возвращать первый точный статус, не маскировать его;
- атомарность всего каталога сегодня не обещать.

Рабочий маршрут:

```text
include/rovelle/manifest.h
→ src/manifest.c
→ cli/main.c
→ tests/manifest_restore_smoke.sh
→ CMakeLists.txt
```

Готово, когда одна команда restore создаёт оба файла, оба `cmp` успешны и
`./tools/rtest` проходит.

## 2. Зафиксировать публичный API

Файл: `include/rovelle/manifest.h`.

Добавить объявление с этой формой:

```c
rovelle_status_t rovelle_manifest_restore(
    const char *store_path,
    const char revision[ROVELLE_SHA256_HEX_SIZE],
    const char *destination_path
);
```

Пока только объявление. Сразу собрать:

```sh
./tools/rbuild
```

Сказать:

> У операции три входа: где CAS, какую revision восстановить и куда положить
> дерево файлов.

## 3. Добавить CLI-команду

Файл: `cli/main.c`.

Сделать ровно четыре изменения:

1. добавить `COMMAND_MANIFEST_RESTORE` в `command_id_t`;
2. добавить строку в `commands[]`;
3. использовать `argc == 6` для трёх аргументов после `manifest restore`;
4. добавить обработчик, который вызывает `rovelle_manifest_restore()`.

Строка справки должна выглядеть так:

```text
manifest restore <store> <revision> <destination>
```

Ошибка CLI:

```text
manifest restore failed: <STATUS>
```

После правки:

```sh
./tools/rbuild
./build/rovelle manifest restore --help
```

Ожидание: проект пока может не собраться, если реализация API ещё отсутствует.
Это нормальная короткая красная стадия. Не начинать менять другие команды.

Сказать:

> CLI теперь знает контракт. Дальше замкну его на manifest-модуль.

## 4. Сделать каркас restore

Файл: `src/manifest.c`.

Добавить функцию `rovelle_manifest_restore()` и пройти этот список по порядку:

```text
1. проверить store_path, revision и destination_path
2. проверить revision через rovelle_hash_is_valid()
3. отказать, если destination уже существует
4. создать destination
5. подготовить временный путь для manifest
6. получить manifest через rovelle_blob_get()
7. открыть временный manifest
8. проверить ROVELLE-MANIFEST-V1
9. пройти по строкам hash<TAB>path
10. проверить безопасный относительный path
11. создать родительские каталоги
12. вызвать rovelle_blob_get() для файла
13. закрыть и удалить временный manifest
14. вернуть первый полученный статус
```

Сейчас написать только пункты 1–6. Затем собрать.

```sh
./tools/rbuild
```

Первый промежуточный результат: функция получает и проверяет manifest-object по
revision, но ещё не восстанавливает записи.

Сказать:

> Я не строю путь `objects/xx/...` второй раз. Revision проходит через тот же
> проверенный `blob get`, что и обычный файл.

## 5. Прочитать manifest

Использовать уже существующий разбор в `rovelle_manifest_publish()` как
ориентир. Не копировать функцию целиком.

Для каждой строки получить:

```text
hash
logical_path
```

На этом шаге проверить:

- строка заканчивается `\n`;
- найден ровно нужный разделитель `TAB`;
- hash проходит `rovelle_hash_is_valid()`;
- logical path не пустой.

После чтения первой корректной записи временно вывести её в debugger или
проверить локально, затем убрать диагностический вывод.

Собрать:

```sh
./tools/rbuild
```

Сказать:

> Revision привёл меня к manifest, а manifest дал адрес blob и место файла в
> будущем каталоге.

## 6. Не выпустить путь за destination

Перед объединением destination и logical path проверить путь.

Чек-лист одного прохода по сегментам:

```text
не начинается с /
не заканчивается /
не содержит \\
между / нет пустого сегмента
сегмент не равен .
сегмент не равен ..
```

Не запрещать любую подстроку `..`: имя `file..txt` допустимо.

Сначала проверить вручную три значения:

```text
server/index.js       → принять
../outside.txt        → отклонить
server/../outside.txt → отклонить
```

Статус небезопасного пути:

```text
ROVELLE_INVALID_ARGUMENT
```

Сказать:

> Hash защищает байты, но не место записи. Поэтому путь проходит отдельную
> проверку до любого создания файла.

## 7. Создать родительские каталоги

Для `server/index.js` должны существовать:

```text
<destination>
<destination>/server
```

Для `public/style.css`:

```text
<destination>
<destination>/public
```

Нужен небольшой внутренний helper, который идёт по сегментам уже проверенного
relative path и создаёт недостающие каталоги. Он не должен принимать полный
произвольный путь вне destination.

После helper восстановить только первый файл вызовом:

```text
rovelle_blob_get(store_path, hash, destination_file_path)
```

Запустить ручную команду restore и остановиться, как только появился
`server/index.js`. Показать его содержимое.

Сказать:

> Первый файл вернулся. Теперь проверяю не новый механизм, а повторение того же
> правила для всех строк manifest.

## 8. Восстановить весь каталог

Убрать временную остановку после первой записи и пройти manifest до конца.

Запустить:

```sh
./build/rovelle manifest restore "$STORE" "$REVISION" "$RESTORED"

find "$RESTORED" -type f -print | sort
cmp "$EXPECTED/server/index.js" "$RESTORED/server/index.js"
cmp "$EXPECTED/public/style.css" "$RESTORED/public/style.css"

./build/rovelle hash "$EXPECTED/server/index.js"
./build/rovelle hash "$RESTORED/server/index.js"
./build/rovelle hash "$EXPECTED/public/style.css"
./build/rovelle hash "$RESTORED/public/style.css"
```

Ожидание:

```text
два файла в restored
оба cmp завершаются кодом 0
пары SHA-256 совпадают
```

Сделать паузу перед этим запуском. Это главный фрагмент для будущего Shorts.

Сказать:

> Я удалил исходный каталог. Остался только revision. По нему Rovelle вернула
> оба файла на нужные пути, и их hashes совпали.

## 9. Добавить один интеграционный тест

Новый файл:

```text
tests/manifest_restore_smoke.sh
```

Не переносить в тест всю ручную демонстрацию. Проверить только публичный цикл:

```text
создать два source-файла
blob put для каждого
записать manifest
manifest publish → revision
manifest restore → destination
cmp первого файла
cmp второго файла
```

Добавить тест в `CMakeLists.txt` рядом с `manifest_verify_smoke` под именем:

```text
manifest_restore_smoke
```

Запустить:

```sh
./tools/rbuild
./tools/rtest
```

Ожидание: пять тестов, все зелёные.

## 10. Один отрицательный сценарий

После успешного полного цикла проверить только один обязательный отказ:

```text
manifest содержит ../outside.txt
→ ROVELLE_INVALID_ARGUMENT
→ файл вне destination не появился
```

Остальные отрицательные случаи не расширять на эфире, если уже прошло больше
90 минут. Записать их в итог как follow-up.

## 11. Финальная демонстрация

Перед запуском сказать:

> Это вся C-вертикаль Rovelle за восемь стримов: файл становится blob, несколько
> blobs становятся revision, а один revision снова становится каталогом.

Показать только это:

```text
source tree
blob hashes
manifest
revision
пустой destination
manifest restore
restored tree
cmp OK
./tools/rtest: 100% passed
```

Не открывать новый рефакторинг после успешной демонстрации.

Финальная фраза:

> C-слой теперь отвечает за immutable artifacts и восстановление revision.
> Следующий этап — Go control plane: приложения, окружения и desired state.

## Если застрял

### После 30 минут

Минимум: команда получает и проверяет manifest по revision.

### После 60 минут

Минимум: восстанавливается один файл из manifest.

### После 90 минут

Не добавлять новые отрицательные сценарии. Довести два файла, `cmp` и полный
`rtest`.

### Если сломался разбор

Сравнить текущий шаг с циклом в `rovelle_manifest_publish()`. Не переписывать
весь parser и не переходить на новый формат.

### Если сломались каталоги

Временно проверить два пути по одному: сначала `server/index.js`, затем
`public/style.css`. Не заменять их плоскими именами в финальной демонстрации.

### Если тесты не помещаются

Сначала закончить ручную демонстрацию и зафиксировать точные команды. Не
объявлять этап завершённым без автоматического теста; перенести только сам тест
в ближайший follow-up.

## Чат и паузы

Проверять чат:

- после первого красного запуска команды;
- после получения manifest по revision;
- после первого восстановленного файла;
- перед финальной демонстрацией;
- сразу после неё.

Каждые 20 минут повторять одну строку:

> Сейчас превращаю один revision ID обратно в проверенный каталог релиза.
