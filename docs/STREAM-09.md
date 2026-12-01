# Стрим 9 — первая модель на Go

> Этот эфир создал учебный прототип решения `shop/production → revision`.
> Он не был пользовательской функцией доставки и не был соединён с C CAS.
> Текущий статус журнала описан в `STREAM-10.md` и
> `STREAM-JOURNAL-REPLAY-RETRO.md`; перед новым эфиром сверить их и не
> повторять уже завершённый replay.

## Результат эфира

К концу стрима объект окружения `shop/production` умеет:

1. принять желаемую revision `revision-a`;
2. заменить её на `revision-b`;
3. отклонить пустой ID и сохранить прежнее значение.

Всё пока живёт только в памяти. HTTP, база данных, журнал событий и связь с
C-хранилищем в этот стрим не входят. Это модель решения, а не доставка релиза.

**Продолжительность:** 60–90 минут. На 60-й минуте достаточно работающего
метода и первого теста. Остальные два теста — завершение, а не новая функция.

## Зачем это Rovelle

C-часть уже умеет превратить файлы в revision и восстановить их обратно:

```text
файлы → CAS → manifest → revision ID
```

Go control plane отвечает на другой вопрос:

```text
какая revision должна работать в shop/production?
```

На этом стриме состояние выглядит так:

```text
Application:     shop
Environment:     production
DesiredRevision: revision-a
```

После завершения программы это значение потеряется. Важно: `SetDesiredRevision()`
пока только меняет поле в памяти. Он не создаёт событие и не обращается к
журналу. Между выбором версии и её сохранением ещё нет связи.

## Что сегодня пишем

```text
control-plane/go.mod
control-plane/environment.go
control-plane/environment_test.go
```

Только одну структуру, один метод и три похожих тестовых сценария.

Сегодня не пишем:

- HTTP API;
- JSON;
- CLI;
- журнал событий;
- SQLite;
- отдельные типы Application и Revision;
- проверку SHA-256;
- вызовы C через cgo.

## Мини-словарь Go перед началом

| Слово | Что означает сегодня |
|---|---|
| module | каталог Go-проекта с файлом `go.mod` |
| package | группа Go-файлов, которые компилируются вместе |
| `struct` | тип с именованными полями |
| `string` | строковое значение |
| method | функция, привязанная к конкретному типу |
| receiver | переменная перед именем метода; здесь `e *Environment` |
| `error` | значение ошибки, которое метод может вернуть |
| `nil` | ошибки нет |
| `:=` | создать локальную переменную и сразу записать значение |

В Go имена с заглавной буквы доступны другим пакетам. Поэтому
`Environment`, `Application` и `SetDesiredRevision` начинаются с заглавной
буквы.

## Перед эфиром — скрыть локальный логин

Один раз выполни в zsh:

```sh
PROMPT='%1~ $ '
RPROMPT=''
clear
```

В приглашении останется только имя текущего каталога. Для сборки и тестов
используй `./tools/stream-go-test`: команда включает `-trimpath` и убирает
домашний каталог из ошибок компилятора.

## 1. Создать Go-модуль — 5–10 минут

**Рабочий каталог:** корень репозитория Rovelle.

```sh
cd "$(git rev-parse --show-toplevel)"
go version
mkdir -p control-plane
cd control-plane
go mod init rovelle-control-plane
```

Ожидается строка о создании `go.mod`. Если файл уже существует, повторно
`go mod init` не запускай.

Покажи содержимое:

```sh
sed -n '1,20p' go.mod
```

В `go.mod` пока важна только строка:

```text
module rovelle-control-plane
```

Она задаёт имя модуля. Сервер, команда и зависимости от неё пока не появляются.

**Дальше:** создать первый Go-файл.

## 2. Создать package и пустой тип — 10–15 минут

**Файл:** `control-plane/environment.go`.

Первая строка каждого файла этого пакета:

```go
package controlplane
```

`package` — ключевое слово. `controlplane` — выбранное имя пакета без дефиса.
Имя модуля в `go.mod` и имя package не обязаны выглядеть одинаково.

Ниже объяви новый тип:

```go
type Environment struct {
}
```

Разбор:

```text
type         объявляем новый тип
Environment имя типа
struct       тип состоит из полей
{ }          тело структуры
```

Проверь первый маленький результат:

```sh
cd "$(git rev-parse --show-toplevel)"
gofmt -w control-plane/environment.go
./tools/stream-go-test
```

Ожидается `[no test files]` и строка `ok` или `?`. Это нормально:
пакет уже компилируется, но тестов ещё нет.

**Дальше:** добавить три строковых поля.

## 3. Добавить поля Environment — 5–10 минут

Синтаксис одного поля:

```go
ИмяПоля string
```

Внутри `Environment` нужны:

| Поле | Тип | Пример |
|---|---|---|
| `Application` | `string` | `shop` |
| `Name` | `string` | `production` |
| `DesiredRevision` | `string` | `revision-a` |

Получится структура из трёх строковых полей. Между именем и типом ставится
пробел; точки с запятой не нужны.

После сохранения снова выполни:

```sh
cd "$(git rev-parse --show-toplevel)"
gofmt -w control-plane/environment.go
./tools/stream-go-test
```

Если компилятор показывает строку с ошибкой, читай её сверху вниз:

```text
./environment.go:строка:столбец: причина
```

Исправь только первую ошибку и повтори команду.

**Дальше:** объявить метод без поведения.

## 4. Собрать сигнатуру метода — 10 минут

Под структурой добавь каркас:

```go
func (e *Environment) SetDesiredRevision(revision string) error {
    return nil
}
```

Это ещё не готовое поведение. Каркас нужен, чтобы отдельно понять синтаксис.

Разбор слева направо:

| Фрагмент | Значение |
|---|---|
| `func` | начинается функция или метод |
| `(e *Environment)` | метод работает с конкретным Environment |
| `e` | короткое имя этого объекта внутри метода |
| `*` | изменения полей сохраняются в исходном объекте |
| `revision string` | один входной аргумент-строка |
| `error` | метод возвращает ошибку или `nil` |
| `return nil` | пока сообщаем, что ошибки нет |

Проверка:

```sh
cd "$(git rev-parse --show-toplevel)"
gofmt -w control-plane/environment.go
./tools/stream-go-test
```

Ожидается успешная компиляция. Поведение пока намеренно неправильное:
revision ещё не записывается.

**Дальше:** добавить одну строку изменения состояния.

## 5. Назначить непустую revision — 5–10 минут

Поле объекта читается через точку:

```go
e.DesiredRevision
```

Присваивание в Go:

```go
e.DesiredRevision = revision
```

Поставь присваивание перед `return nil`. Поля `Application` и `Name`
трогать не нужно.

Логика метода на этом этапе:

```text
получить revision
→ записать её в DesiredRevision
→ вернуть nil
```

Снова отформатируй и собери:

```sh
cd "$(git rev-parse --show-toplevel)"
gofmt -w control-plane/environment.go
./tools/stream-go-test
```

**Дальше:** не позволить пустой строке стереть прежнее значение.

## 6. Вернуть первую Go-ошибку — 10 минут

Для создания простой ошибки нужен стандартный пакет `errors`.

Импорт располагается сразу после `package`:

```go
import "errors"
```

Синтаксис условия:

```go
if условие {
    действие
}
```

Нужное условие уже известно:

```text
revision равна пустой строке
```

Фрагменты, из которых собирается ветка:

```go
revision == ""
return errors.New("revision must not be empty")
```

Важно поставить проверку **до присваивания**. Тогда при ошибке старое значение
`DesiredRevision` останется нетронутым.

Итоговый алгоритм метода:

```text
если revision пустая
    вернуть ошибку
иначе
    записать revision
    вернуть nil
```

Проверка компиляции:

```sh
cd "$(git rev-parse --show-toplevel)"
gofmt -w control-plane/environment.go
./tools/stream-go-test
```

Если увидишь `imported and not used`, значит `errors` импортирован, но
`errors.New` ещё не вызывается. В Go неиспользуемые импорты — ошибка сборки.

**Дальше:** доказать поведение первым тестом.

## 7. Написать первый Go-тест — 15 минут

**Файл:** `control-plane/environment_test.go`.

Начало файла:

```go
package controlplane

import "testing"
```

Функция теста всегда начинается с `Test` и принимает `t *testing.T`:

```go
func TestSetDesiredRevision(t *testing.T) {
    // подготовка
    // действие
    // проверки
}
```

### Подготовка объекта

Литерал структуры:

```go
env := Environment{
    Application: "shop",
    Name:        "production",
}
```

`:=` создаёт локальную переменную `env`. Поле `DesiredRevision` можно не
указывать: начальным значением строки будет `""`.

### Вызов метода

```go
err := env.SetDesiredRevision("revision-a")
```

Теперь `err` хранит ошибку, а `env` — изменённое окружение.

### Две обязательные проверки

Ошибка не ожидалась:

```go
if err != nil {
    t.Fatalf("unexpected error: %v", err)
}
```

Revision должна измениться:

```go
if env.DesiredRevision != "revision-a" {
    t.Fatalf("desired revision = %q", env.DesiredRevision)
}
```

`t.Fatalf` останавливает текущий тест. `%v` печатает ошибку, а `%q`
печатает строку в кавычках — пустое значение будет видно как `""`.

Также проверь, что `Application` и `Name` не изменились. Эти две проверки
составь по тому же шаблону `if ... != ... { t.Fatalf(...) }`.

Запуск только первого теста:

```sh
cd "$(git rev-parse --show-toplevel)"
gofmt -w control-plane/environment.go control-plane/environment_test.go
./tools/stream-go-test -v -run TestSetDesiredRevision
```

Ожидается:

```text
=== RUN   TestSetDesiredRevision
--- PASS: TestSetDesiredRevision
PASS
```

**Дальше:** добавить два теста по готовому шаблону.

## 8. Проверить замену и пустую строку — 15 минут

Не вводи новый механизм. Скопируй форму первого теста и поменяй только
подготовку, вызов и ожидаемый результат.

| Тест | Начальное значение | Аргумент | Ожидание |
|---|---|---|---|
| `TestReplaceDesiredRevision` | `revision-a` | `revision-b` | ошибка `nil`, стало `revision-b` |
| `TestRejectEmptyRevision` | `revision-a` | `""` | ошибка не `nil`, осталось `revision-a` |

Для начального значения добавь поле в литерал:

```go
DesiredRevision: "revision-a",
```

Для проверки ожидаемой ошибки условие меняется:

```go
if err == nil {
    t.Fatal("expected an error")
}
```

Во всех тестах `Application == "shop"` и `Name == "production"`.

## Финальная проверка

```sh
cd "$(git rev-parse --show-toplevel)"
gofmt -w control-plane/environment.go control-plane/environment_test.go
./tools/stream-go-test -v
```

Готово, когда видны:

```text
--- PASS: TestSetDesiredRevision
--- PASS: TestReplaceDesiredRevision
--- PASS: TestRejectEmptyRevision
PASS
ok
```

После проверки вернись из терминала к методу и коротко объясни порядок:

```text
сначала проверка входа
→ потом изменение состояния
→ затем nil
```

## Если застрял

### На структуре

Оставь только `Environment` с тремя полями и добейся успешной компиляции.
Не начинай метод, пока структура не собирается.

### На методе

Сначала оставь каркас с `return nil`. Потом добавь присваивание. Только после
повторной успешной сборки добавляй ветку ошибки.

### На тестах

Доведи до PASS только `TestSetDesiredRevision`. Это уже наблюдаемое
доказательство первого поведения. Замену и пустой ID перенеси на следующий
сеанс, если эфир дошёл до 90 минут.

## Одна фраза после результата

Можно сказать:

> Теперь control plane умеет хранить выбранную revision для одного окружения и
> не стирает её пустым значением.

Забыл сказать — просто продолжай. Других упражнений по речи на этом эфире нет.

## Что будет дальше

Следующий шаг — записывать изменения desired revision в append-only журнал и
восстанавливать состояние после перезапуска. В этот стрим журнал не начинаем.
