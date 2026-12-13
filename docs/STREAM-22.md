# Стрим 22 · Может ли Rust сам узнать, какой релиз нужен?

> **Результат.** Запускаем одну команду Rust. Она вызывает Go и печатает ID из журнала. При ошибке Go ни один ID не принимается.
>
> **Где.** [agent/examples/assignment.rs](../agent/examples/assignment.rs), новая функция read_assignment.
>
> **Первые 5 минут.** Запусти опыт ниже. В [скрипте](../tools/stream-21-demo.sh) найди, кто сегодня передаёт ответ Go в Rust.

## 1. Повторить опыт · 5 минут

Все команды выполняй из корня Rovelle в одном терминале.

```sh
sh tools/stream-21-demo.sh
```

Для local увидишь exit=0, для prod — exit=1. Сейчас между Go и Rust стоит
файл и перенаправление stdin. Оставь этот способ рабочим для сравнения.

## 2. Получить ответ процесса · 20 минут

В примере assignment добавь функцию

```rust
fn read_assignment(replay: &std::path::Path, journal: &std::path::Path) -> Result<String, String>
```

Первый путь ведёт к исполняемому файлу Go, второй — к журналу.
Посмотри на Command в [prepare_revision](../agent/src/main.rs).
Здесь понадобится output(), чтобы получить stdout вместе с кодом завершения.
Передай путь к журналу отдельным аргументом. Различай ошибку старта,
неуспешный статус и невалидный UTF-8. Верни весь stdout без trim.

```sh
cargo check --manifest-path agent/Cargo.toml --example assignment
```

Ожидай Finished. Пока функция не вызвана, возможно предупреждение dead_code.
Дальше подключи её к main.

## 3. Прочитать реальный журнал · 20 минут

В main сохрани чтение stdin без аргументов. При двух путях вызови
read_assignment и передай результат существующей parse_assignment.
При другом числе аргументов покажи подсказку и верни ненулевой код.
Для проверки создай временный каталог и журнал в текущем терминале.

```sh
demo=$(mktemp -d)
go -C control-plane build -o "$demo/replay" ./cmd/journal-replay
printf '%s\n' '{"type":"revision_promoted","application":"demo","environment":"local","revision":"799484352c735c4a492bf4bc69d62c0e3e75a446a93f88350f7674fa553b258c"}' > "$demo/local.jsonl"
cargo run --quiet --manifest-path agent/Cargo.toml --example assignment -- "$demo/replay" "$demo/local.jsonl"
```

Увидишь «принято» и полный ID, начинающийся с 799484352c. Затем проверь сбой.

## 4. Что если Go не смог прочитать журнал · 10 минут

В том же терминале оставь программу прежней и укажи отсутствующий файл.

```sh
cargo run --quiet --manifest-path agent/Cargo.toml --example assignment -- "$demo/replay" "$demo/missing.jsonl"
echo "$?"
sh tools/stream-21-demo.sh
cargo test --manifest-path agent/Cargo.toml assignment
```

Первый запуск сообщает об ошибке Go и возвращает ненулевой код без «принято».
Старый опыт по-прежнему даёт 0 и 1, семь тестов проходят. На этом заканчиваем.
Если к часу готов только успешный путь, зафиксируй его и оставь проверку отказа следующей точкой. Цикл watch сегодня не меняем.
