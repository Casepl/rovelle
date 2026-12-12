# Стрим 19 · Rust-агент восстанавливает назначенный релиз

> **Результат.** Go сообщает, что окружению назначена версия B.
> Rust-агент готовит её из хранилища, пропускает готовый каталог при
> повторном запуске и восстанавливает его, если он пропал.
>
> **Где начинаем.** `agent/src/main.rs`, crate `rovelle-agent` уже создан.
> **Первые 5 минут.** Запусти crate, затем выведи четыре пробных аргумента.

Первый рабочий результат — восстановить B через Rust в блоке 2. Цель
эфира — дойти до повторного запуска и восстановления пропавшего каталога
в блоке 3. После каждого шага запускай указанную команду и сверяй вывод.

## 1. Проверить запуск

```sh
cd /Users/ssshcherbachenko/Rovelle/agent && cargo run --quiet
```

Ожидай `Hello, world!`. Открой `agent/src/main.rs` в редакторе и оставь
терминал в `Rovelle/agent`. Все команды Cargo ниже выполняются из этой папки.
(Для свежего checkout см. [создание crate](#если-папки-agent-ещё-нет).)

## 2. Восстановить ревизию через C CLI

### 2.1. Увидеть аргументы в Rust

В `agent/src/main.rs` замени `println!("Hello, world!");` внутри `main` на
две диагностические строки.

```rust
let args: Vec<_> = std::env::args_os().skip(1).collect();
println!("{args:?}");
```

`args_os()` даёт аргументы процесса по одному. Первый элемент — имя
запущенной программы. `.skip(1)` пропускает его, `.collect()` собирает
остальные в `Vec` (список), а `:?` показывает весь список для отладки.
`_` просит компилятор вывести тип элементов. Запусти из `Rovelle/agent`.

```sh
cargo run --quiet -- one two three four
```

Ожидай `["one", "two", "three", "four"]`. Всё после `--` Cargo передаёт
твоей программе. Теперь добавь проверку длины.

### 2.2. Принять ровно четыре аргумента

В `main` сразу после `let args` добавь условие `if args.len() != 4`.
Внутри условия напечатай подсказку через `eprintln!` и закончи программу
вызовом `std::process::exit(2)`. `eprintln!` пишет в stderr, где обычно
находятся сообщения об ошибках. Используй такой текст подсказки.

```text
usage: rovelle-agent <rovelle-bin> <store> <revision> <target>
```

```sh
cargo run --quiet -- one two three
printf 'exit=%s\n' "$?"
```

Ожидай подсказку и `exit=2`. После проверки можно обращаться к каждому из
четырёх элементов по индексу. На следующем шаге задай в `main` переменные
по таблице. Например, `let rovelle_bin = Path::new(&args[0]);`.

| Элемент | Переменная в `main` | Значение |
| --- | --- | --- |
| `args[0]` | `rovelle_bin` | `Path::new(&args[0])`, путь до C CLI |
| `args[1]` | `store` | `Path::new(&args[1])`, путь до хранилища |
| `args[2]` | `revision` | `args[2].as_os_str()`, ID ревизии |
| `args[3]` | `target` | `Path::new(&args[3])`, путь для каталога релиза |

`&` здесь передаёт ссылку на значение из списка. `Path::new` позволяет
работать с ним как с путём. Для ID достаточно ссылки `&OsStr` на строку
из аргументов процесса.

### 2.3. Запустить C CLI и прочитать его результат

Над `fn main()` добавь импорты `std::path::Path`, `std::ffi::OsStr` и
`std::process::Command` через `use`. Подключение `Path` выглядит как
`use std::path::Path;`. После `main` добавь функцию с такой сигнатурой.

```rust
fn prepare_revision(
    rovelle_bin: &Path,
    store: &Path,
    revision: &OsStr,
    target: &Path,
) -> Result<(), String>
```

`Result<(), String>` означает, что функция возвращает `Ok(())` при успехе
или `Err` со строкой ошибки. `()` — пустое значение. Место, где Rust
запускает команду, по смыслу соответствует `exec.Command(...).Run()` из
Go. В примере эту роль выполняет `printf`.

```rust
let mut command = Command::new("printf");
command.arg("%s\n").arg("hello");
match command.status() {
    Ok(status) => println!("Успех: {}", status.success()),
    Err(error) => eprintln!("Не удалось запустить printf: {error}"),
}
```

`mut` позволяет менять `command`, добавляя аргументы. Для агента передай
в `Command::new` параметр `rovelle_bin`. Следом добавь пять аргументов в
порядке из строки ниже.

```text
manifest   restore   store   revision   target
```

Первые два — строки `"manifest"` и `"restore"`. Остальные три — параметры
функции. После `status()` различи три случая.

| Что вернулось | Что возвращает `prepare_revision` |
| --- | --- |
| `Err(error)` | `Err` с сообщением о том, что C CLI не запустился |
| `Ok(status)` и `status.success()` | `Ok(())` |
| `Ok(status)` и ненулевой код выхода | `Err` со статусом C CLI |

`format!("C CLI завершился со статусом {status}")` создаёт строку для
`Err`. `status()` ждёт завершения процесса и оставляет его сообщения в
терминале. Поэтому при ненулевом коде там останется причина от C CLI.
Чтобы обработать успешный статус отдельной веткой `match`, укажи условие
после шаблона: `Ok(status) if status.success() => ...`. Эту ветку поставь
перед общей веткой `Ok(status)`.

Теперь в `main` убери диагностический `println!("{args:?}")` и вызови
`prepare_revision` с аргументами из таблицы. Разбери результат через
`match`. При `Ok(())` выведи `prepared <revision>`, при `Err(error)`
выведи ошибку через `eprintln!` и заверши процесс с кодом `1`.
Для вывода ID как текста используй `revision.to_string_lossy()`.

Из `Rovelle/agent` запусти проверку компиляции.

```sh
cargo check
```

Если ошибок компиляции нет, переходи к запуску с настоящим ID.

### 2.4. Восстановить B из настоящего хранилища

Сначала отдельно посмотри, что печатает чтение Go-журнала.

```sh
go -C ../control-plane run ./cmd/journal-replay ../work/stream-19-agent-demo/desired.jsonl
```

Первая часть строки — `demo/local`, вторая — ID ревизии B. В следующем
командном блоке `${selection##* }` оставляет только ID. `mktemp -d`
создаёт новый родительский каталог. Путь `prepared` появится внутри него
после запуска C CLI. Пути с `../` ведут из `agent/` обратно в корень Rovelle.

```sh
cd /Users/ssshcherbachenko/Rovelle/agent &&
  demo=../work/stream-19-agent-demo &&
  selection=$(go -C ../control-plane run ./cmd/journal-replay "$demo/desired.jsonl") &&
  run_dir=$(mktemp -d) &&
  cargo run --quiet -- \
    ../build/rovelle "$demo/store" "${selection##* }" "$run_dir/prepared" &&
  cat "$run_dir/prepared/VERSION"
```

**Блок 2 готов**, когда агент напечатал `prepared <revision>`, а `cat`
показал `version B`. Этот запуск проверяет весь путь от Go-журнала до файла
на диске. Если `cargo run` вернул ошибку, оставайся на этом шаге.

## 3. Сверить назначение с диском

В блоке 2 последний аргумент указывает точный путь, куда восстановить релиз.
В блоке 3 передадим общий каталог, а имя подпапки агент возьмёт из ID
ревизии. Первый шаг — проверить этот ID. Рабочий вызов `prepare_revision`
пока остаётся в `main`.

### 3.1. Проверить ID, сохранив текущий запуск

В `main` замени `args[2].as_os_str()` на `args[2].to_str()`. Разбери ответ
через `match`. `Some(revision)` даёт `&str`. `None` означает, что аргумент
нельзя прочитать как текст. Если получишь `None` или ID не пройдёт проверку,
напечатай причину и верни код `2`. Корректный ID занимает 64 байта и содержит
только `0–9` и `a–f`. Для проверки возьми `revision.len()` и
`revision.bytes().all(...)`. Внутри `all` диапазон можно проверить так:
`(b'a'..=b'f').contains(&byte)`.

В вызове `prepare_revision` передай `OsStr::new(revision)` на месте ID.
Для вывода успеха достаточно `println!("prepared {revision}")`, поскольку
ID уже строка. Пока четвёртый аргумент остаётся точным путём к релизу.

Из `Rovelle/agent` проверь короткий ID.

```sh
run_dir=$(mktemp -d)
cargo run --quiet -- ../build/rovelle ../work/stream-19-agent-demo/store abc "$run_dir/prepared"
printf 'exit=%s\n' "$?"
```

Ожидай свою подсказку о неправильном ID и `exit=2`. Затем повтори блок 2.4
с настоящим ID. Когда снова увидишь `version B`, переходи к `reconcile_once`.

### 3.2. Определить, готов ли релиз

Теперь четвёртый аргумент будет указывать на существующий каталог релизов.
В нём агент будет искать подпапку с именем ревизии.

```text
rovelle-agent <rovelle-bin> <store> <revision> <revisions-dir>
```

Рядом с `prepare_revision` опиши результат `enum PrepareOutcome` с двумя
вариантами `Prepared` и `AlreadyPrepared`. `enum` позволяет функции
сообщить, что именно произошло. В коде вариант записывается, например,
как `PrepareOutcome::Prepared`. Затем добавь `reconcile_once`.

```rust
fn reconcile_once(
    rovelle_bin: &Path,
    store: &Path,
    revision: &str,
    revisions_dir: &Path,
) -> Result<PrepareOutcome, String>
```

В начале `reconcile_once` получи путь `revisions_dir.join(revision)`.
`.join()` создаёт `PathBuf`, то есть путь, которым владеет функция. Его
можно передать как `&path` в `std::fs::symlink_metadata`. Разбери результат
через `match`, как в блоке 2.3.

- `Ok(info)`, где `info.file_type().is_dir()` — верни `Ok(PrepareOutcome::AlreadyPrepared)`.
- `Ok(info)` для файла или ссылки — верни ошибку с путём. Для печати пути используй `path.display()`.
- `Err(error)` с `error.kind() == std::io::ErrorKind::NotFound` — переходи к подготовке. Остальные ошибки верни вызывающему коду.

### 3.3. Подготовить каталог и перенести его на место

1. Собери путь `revisions_dir.join(format!(".preparing-{revision}"))`.
   Создай его через `std::fs::create_dir`. Если каталог уже есть, верни
   ошибку. После успешного создания ещё раз проверь готовый путь по
   правилам из блока 3.2 на случай, если его создал другой запуск.
2. Если релиз ещё нужен, получи дочерний путь через `.join("release")`
   и передай его в `prepare_revision`. Преобразуй ID обратно в `&OsStr`
   через `OsStr::new(revision)`. Дочернюю папку создаст C CLI.
3. При `Ok(())` от C вызови `std::fs::rename` с двумя путями. Первый —
   `.preparing-<revision>/release`, второй — `<revisions-dir>/<revision>`.
   Успешный перенос означает `Ok(PrepareOutcome::Prepared)`.
4. Сохрани результат подготовки в переменной, чтобы вызвать
   `std::fs::remove_dir_all` для своего `.preparing-<revision>` и при
   успехе, и при ошибке. Если очистка тоже упала, сохрани обе причины.
   Ошибки файловой системы можно превратить в `String` через
   `.map_err(|error| error.to_string())`.

На шаге с очисткой `?` внутри `reconcile_once` вернёт ошибку из всей
функции. Один способ сохранить результат для очистки — вынести работу во
вспомогательную функцию и сначала принять её `Result` в переменную. Так
ошибка восстановления вернётся в `reconcile_once`, где ещё можно удалить
рабочий каталог.

В `main` вызови `reconcile_once` вместо `prepare_revision`. В `match`
сопоставь `Ok(PrepareOutcome::Prepared)` с `prepared <revision>`,
`Ok(PrepareOutcome::AlreadyPrepared)` с `already prepared <revision>`.
Для `Err(error)` сохрани код `1` и сообщение в stderr. Выполни `cargo check`
из блока 2.3, затем переходи к трём запускам.

**Проверка из `Rovelle/agent`.** Команды используют один каталог на три
запуска. Вместо удаления первого результата переносим его, чтобы сравнить
байты после восстановления.

```sh
(
  set -eu
  cd /Users/ssshcherbachenko/Rovelle/agent
  demo=../work/stream-19-agent-demo
  selection=$(go -C ../control-plane run ./cmd/journal-replay "$demo/desired.jsonl")
  revision=${selection##* }
  run_dir=$(mktemp -d)
  mkdir "$run_dir/revisions"
  run_agent() {
    cargo run --quiet -- \
      ../build/rovelle "$demo/store" "$revision" "$run_dir/revisions"
  }

  run_agent
  cat "$run_dir/revisions/$revision/VERSION"
  run_agent
  mv "$run_dir/revisions/$revision" "$run_dir/first"
  run_agent
  cmp "$run_dir/first/VERSION" "$run_dir/revisions/$revision/VERSION"
  printf 'Содержимое после восстановления совпало\n'
)
```

Ожидай `prepared`, `version B`, `already prepared`, затем снова `prepared`
и подтверждение `cmp`. Дальше проверь, что ошибка C не оставляет готовую ревизию.

## 4. Проверить отказ подготовки

В `reconcile_once` проверь границу публикации каталога. Неизвестная ревизия
должна завершиться с ошибкой, даже если C успел создать свой рабочий каталог.

```sh
cd /Users/ssshcherbachenko/Rovelle/agent
demo=../work/stream-19-agent-demo
run_dir=$(mktemp -d)
mkdir "$run_dir/revisions"
unknown=$(printf '%064d' 0)
exit_code=0
cargo run --quiet -- \
  ../build/rovelle "$demo/store" "$unknown" "$run_dir/revisions" \
  >"$run_dir/agent.out" || exit_code=$?
printf 'exit=%s\n' "$exit_code"
test "$exit_code" -eq 1 && test ! -s "$run_dir/agent.out" &&
  test ! -e "$run_dir/revisions/$unknown" &&
  test ! -e "$run_dir/revisions/.preparing-$unknown" &&
  printf 'Ревизия отклонена, рабочий каталог очищен\n'
```

Ожидай `ROVELLE_NOT_FOUND`, `exit=1` и подтверждение очистки. Основной финиш
эфира — три запуска из блока 3. Если они заняли весь час, проверку отказа
можно перенести на следующий эфир.

## Демо перед эфиром

`work/stream-19-agent-demo` уже содержит журнал и хранилище версии B.
Код Go выбирает ревизию, агент вызывает существующий C restore. Это локальная
фаза `prepare`. Запуском приложения и переключением трафика занимаются
следующие слои. [Архитектура доставки](ARCHITECTURE.md#8-release-delivery-и-activation)

Если нужен новый комплект демо, из корня Rovelle выполни команды ниже.
При отсутствии `build/rovelle` сначала запусти `./tools/rbuild`.

```sh
cd /Users/ssshcherbachenko/Rovelle
demo=work/stream-19-agent-demo
mkdir -p "$demo" &&
  printf 'version B\n' > "$demo/VERSION" &&
  blob=$(./build/rovelle blob put "$demo/store" "$demo/VERSION") &&
  printf 'ROVELLE-MANIFEST-V1\n%s\tVERSION\n' "$blob" > "$demo/release.rvl" &&
  revision=$(./build/rovelle manifest publish "$demo/store" "$demo/release.rvl") &&
  printf '{"type":"revision_promoted","application":"demo","environment":"local","revision":"%s"}\n' \
    "$revision" > "$demo/desired.jsonl"
```

## Если папки `agent` ещё нет

Выполни эту команду один раз из корня Rovelle. После создания она сразу
откроет нужную папку в терминале и запустит crate.

```sh
cd /Users/ssshcherbachenko/Rovelle &&
  cargo new --bin --vcs none --name rovelle-agent agent &&
  cd agent &&
  cargo run --quiet
```
