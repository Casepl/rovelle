# Финал Go-этапа — запуск, переключение и откат из журнала

> **Результат.** Один адрес отвечает версией A, переключается на готовую B
> и возвращается на A без сборки. После остановки Rovelle читает журнал,
> восстанавливает выбранный релиз из CAS и снова его запускает.
>
> **Демо готово.** Релизы A и B, журнал и команды запуска уже лежат в
> `work/stream-18-demo`. Можно сразу начинать с блока 1.
>
> **Где начинаем.** `control-plane/cmd/local-run-journal/main.go`.
> **Первые 7 минут.** Создай `main.go` по образцу `journal-replay` и проверь,
> что новая команда печатает ID ревизии A.

5 декабря 2026. Четыре оставшихся шага собраны в один эфир. Запуск из журнала
идёт первым, чтобы сегодня закрыть самостоятельный результат
[ROVELLE-2](http://localhost:3100/projects/rovelle/tasks/2). Затем берём
вторую версию, переключение и откат. Оценка для всех четырёх блоков — 75–90
минут при готовом демо.

## 1. Запустить выбранную ревизию из журнала · 25–30 минут

**1.1. Создать команду и прочитать ID.** Из корня репозитория создай каталог.

```sh
cd /Users/ssshcherbachenko/Rovelle
mkdir -p control-plane/cmd/local-run-journal
```

Создай в нём `main.go` по образцу [существующего journal-replay](../control-plane/cmd/journal-replay/main.go).
Оставь `package main`, импорты и проверку одного аргумента. В подсказке
укажи `usage: local-run-journal <journal>`. Передай `os.Args[1]` в
`controlplane.ReplayJournal`. При ошибке выведи её в stderr и заверши с
кодом 1. При успехе последняя строка в `main` —
`fmt.Println(env.DesiredRevision)`, если назвал результат `env`.

```sh
go -C control-plane run ./cmd/local-run-journal ../work/stream-18-demo/desired.jsonl
cat work/stream-18-demo/a.id
```

Успех — обе команды печатают одинаковый ID. Только после этой проверки
расширь аргументы и добавь восстановление.

**1.2. Подключить восстановление и запуск.** Текущий контракт команды:

```text
local-run-journal <journal> <rovelle-bin> <store> <target> <launcher-bin> <ready-url> -- <program> [args...]
```

- `rovelle-bin` — C CLI. Вызови его через `exec.Command` с аргументами
  `manifest restore <store> <DesiredRevision> <target>`. Для показа
  передай ещё не созданный дочерний путь внутри временного каталога.
- `launcher-bin` — уже написанный `local-run-ready`. Передай ему
  `<target> <ready-url> -- <program> [args...]` и выведи его stdout и
  stderr в терминал. В Go сохрани исходную причину ошибки чтения, restore
  или запуска. Ошибка аргументов даёт код 2, ошибка операции — код 1.
  До запуска дочитай журнал и проверь результат restore.

**Терминал A.** После написания команды собери и запусти её.

```sh
cd /Users/ssshcherbachenko/Rovelle
demo=work/stream-18-demo
run_dir=$(mktemp -d -t rovelle-stream)
go -C control-plane build -o "$run_dir/local-run-journal" ./cmd/local-run-journal &&
  "$run_dir/local-run-journal" "$demo/desired.jsonl" ./build/rovelle \
    "$demo/store" "$run_dir/restored" "$demo/local-run-ready" \
    http://127.0.0.1:3416/readyz -- node server/index.js
```

**Терминал B.** `curl -fsS --max-time 2 http://127.0.0.1:3416/` возвращает
`version A` после строки `ready` в A. Контроль ошибки нужен отдельным
запуском после остановки A. Укажи `desired.jsonl.missing` вместо журнала и
проверь код `1` и отсутствие нового `listening`. Повтори с настоящим
журналом и каталогом `work/stream-18-demo/missing-store`, чтобы проверить
остановку при ошибке восстановления.

**Готово.** Запуск получает ревизию из журнала и стартует её из свежего
каталога. Оставь A запущенной для следующего блока.

## 2. Подготовить B рядом с A · 10 минут

В этом блоке работаем в терминале. Два уже опубликованных релиза имеют разные
ID и разные порты. Первый процесс оставь в терминале A.

**Терминал B, из корня репозитория.**

```sh
cd /Users/ssshcherbachenko/Rovelle
./work/stream-18-demo/local-run work/stream-18-demo/restored-b -- node server/index.js
```

**Свободный терминал.**

```sh
curl -fsS --max-time 2 http://127.0.0.1:3416/
curl -si --max-time 2 http://127.0.0.1:3417/readyz
```

Видны `version A` и `503` от B. Оставь B в прогреве до первой попытки
переключения. Дальше добавляем один адрес для клиентов.

## 3. Переключить запросы на готовую B · 25–30 минут

Открой `control-plane/cmd/local-gateway/main.go`. Начни с одного маршрута
`/`, проксирующего запросы на A. `httputil.NewSingleHostReverseProxy`
принимает `*url.URL` и возвращает готовый HTTP-обработчик. Запусти gateway
по команде ниже и проверь `curl -fsS http://127.0.0.1:3418/`.
Ожидай `version A`, затем добавь активацию.

| Что запускаем | Адрес для стрима | Проверка готовности |
| --- | --- | --- |
| Gateway | `127.0.0.1:3418` | |
| Версия A | `http://127.0.0.1:3416` | `http://127.0.0.1:3416/readyz` |
| Версия B | `http://127.0.0.1:3417` | `http://127.0.0.1:3417/readyz` |

Три адреса передаются явно. Gateway проверяет `/readyz` на адресе каждой
версии. Указывай флаги перед путём к журналу и двумя ID ревизий.

```text
local-gateway --listen <host:port> --a-url <url> --b-url <url>
              <journal> <a-revision> <b-revision>
GET  /              → ответ выбранного backend
POST /activate/a    → запрос активации A
POST /activate/b    → запрос активации B
```

- Собери прокси для A и B из переданных URL. При старте прочитай
  `DesiredRevision` через `ReplayJournal` и сопоставь по ID с подходящим
  прокси. При ошибке журнала или неизвестном ID заверши запуск с ошибкой.
  Для начального показа подними A до запуска gateway.
- В обработчике активации вызови `CheckHTTPReady(ctx, readyURL)` с
  дедлайном в две секунды. При возврате ошибки ответь `503` и оставь
  выбранный backend и журнал прежними.
- После успешной проверки вызови
  `env.PromoteRevision(journalPath, revisionID) (Environment, error)`.
  При ошибке записи верни `500` и сохрани прежний backend в памяти. При
  успехе опубликуй новый backend для запросов и верни `204`.
  Mutex сериализует запись и активацию. Обработчик запроса берёт текущий
  прокси через `active.Load()`.

**Терминал gateway, из корня репозитория.**

```sh
cd /Users/ssshcherbachenko/Rovelle
go -C control-plane build -o ../work/stream-18-demo/local-gateway ./cmd/local-gateway &&
  ./work/stream-18-demo/local-gateway \
    --listen 127.0.0.1:3418 \
    --a-url http://127.0.0.1:3416 --b-url http://127.0.0.1:3417 \
    work/stream-18-demo/desired.jsonl \
    "$(cat work/stream-18-demo/a.id)" "$(cat work/stream-18-demo/b.id)"
```

**Свободный терминал.** Сначала отказ, затем успешное переключение.

```sh
curl -fsS --max-time 2 http://127.0.0.1:3418/
curl -si --max-time 4 -X POST http://127.0.0.1:3418/activate/b
curl -fsS --max-time 2 http://127.0.0.1:3418/
curl -fsS --max-time 2 -X POST http://127.0.0.1:3417/demo/ready
curl -si --max-time 4 -X POST http://127.0.0.1:3418/activate/b
curl -fsS --max-time 2 http://127.0.0.1:3418/
```

**Готово.** Через один адрес видно `A → 503 при активации → A → 204 → B`.
После отказа `journal-replay` показывает ID A, после успеха — ID B.
Дальше проверяем, что выбор B переживает перезапуск, и откатываемся на A.

## 4. Перезапустить выбранную B и откатить на A · 15–20 минут

Оставь процесс A запущенным для отката. Убедись, что gateway уже отдаёт
`version B`, затем останови gateway и B через Ctrl-C.

**Терминал B.** Запусти B из того же журнала. Команда восстановит её в новый
каталог.

```sh
cd /Users/ssshcherbachenko/Rovelle
demo=work/stream-18-demo
run_dir=$(mktemp -d -t rovelle-restart)
go -C control-plane build -o "$run_dir/local-run-journal" ./cmd/local-run-journal &&
  "$run_dir/local-run-journal" "$demo/desired.jsonl" ./build/rovelle \
    "$demo/store" "$run_dir/restored" "$demo/local-run-ready" \
    http://127.0.0.1:3417/readyz -- node server/index.js
```

**Свободный терминал.** Сразу после `listening on 3417` отправь сигнал
готовности.

```sh
curl -fsS --max-time 2 -X POST http://127.0.0.1:3417/demo/ready
```

После `ready` снова подними gateway командой из блока 3. Первый запрос
`curl -fsS --max-time 2 http://127.0.0.1:3418/` должен вернуть `version B`.
Теперь покажи откат на A через тот же обработчик активации.

```sh
cd /Users/ssshcherbachenko/Rovelle
curl -si --max-time 4 -X POST http://127.0.0.1:3418/activate/a
curl -fsS --max-time 2 http://127.0.0.1:3418/
go -C control-plane run ./cmd/journal-replay ../work/stream-18-demo/desired.jsonl
cat work/stream-18-demo/a.id
```

Видны `204`, `version A` и прежний ID A. Покажи последние три события выбора
`A → B → A` командой `tail -n 3 work/stream-18-demo/desired.jsonl`.
Останови gateway и оба процесса через Ctrl-C.

```sh
cd /Users/ssshcherbachenko/Rovelle/control-plane
go test ./... -count=1 && go vet ./...
```

**На 60-й минуте** сверь результат блока 1. Если там ещё есть проблема,
сначала доведи до `ready` запуск из журнала. **К 90-й минуте** зафиксируй
последнюю проверенную цепочку. Весь локальный Go-этап закрыт после
`503 → A → B → A`, повторного запуска по журналу и зелёных проверок.
Если успели до `ready` в блоке 1, есть отдельный результат ROVELLE-2.
Переход к Rust-агенту — после финальной проверки. Short остаётся
необязательным.

## Восстановление демо, если файлы потерялись

Используй этот блок, если нужно заново создать `work/stream-18-demo`.
A готова при старте, B отвечает `503` до POST. Команды создают отдельный
CAS и сохраняют имеющийся журнал при повторном запуске.

```sh
cd /Users/ssshcherbachenko/Rovelle
test -x ./build/rovelle || ./tools/rbuild
bash <<'DEMO'
set -euo pipefail
demo=work/stream-18-demo
mkdir -p "$demo/store"

for version in A B; do
  variant=a
  port=3416
  if [ "$version" = B ]; then
    variant=b
    port=3417
  fi
  dir="$demo/source-$variant"
  mkdir -p "$dir/server"
  cat > "$dir/server/index.js" <<JS
const http = require("node:http");
let ready = "$version" === "A";
const port = $port;
http.createServer((request, response) => {
  if (request.method === "POST" && request.url === "/demo/ready") {
    ready = true;
    return response.end("ready flag set\n");
  }
  if (request.url === "/readyz") {
    response.statusCode = ready ? 200 : 503;
    return response.end(ready ? "ready\n" : "warming up\n");
  }
  if (request.url === "/") {
    return response.end("version $version\n");
  }
  response.statusCode = 404;
  response.end("not found\n");
}).listen(port, "127.0.0.1", () => console.log("listening on", port));
JS
  blob=$(./build/rovelle blob put "$demo/store" "$dir/server/index.js")
  printf 'ROVELLE-MANIFEST-V1\n%s\tserver/index.js\n' "$blob" > "$demo/$variant.rvl"
  ./build/rovelle manifest publish "$demo/store" "$demo/$variant.rvl" > "$demo/$variant.id"
done

if [ ! -e "$demo/desired.jsonl" ]; then
  printf '{"type":"revision_promoted","application":"demo","environment":"local","revision":"%s"}\n' \
    "$(cat "$demo/a.id")" > "$demo/desired.jsonl"
fi

if [ ! -e "$demo/restored-b" ]; then
  ./build/rovelle manifest restore "$demo/store" "$(cat "$demo/b.id")" "$demo/restored-b"
fi
go -C control-plane build -o "../$demo/local-run" ./cmd/local-run
go -C control-plane build -o "../$demo/local-run-ready" ./cmd/local-run-ready
go -C control-plane run ./cmd/journal-replay "../$demo/desired.jsonl"
DEMO
```

Для первого захода ожидай `demo/local <id A>`. Если уже прошёл финал и
хочешь повторить показ с чистой историей, перемести `desired.jsonl` в
резервную копию и запусти подготовку снова. Перед эфиром проверь, что порты
`3416`, `3417` и `3418` свободны.

Уже есть `ReplayJournal`, `Environment.PromoteRevision`, C restore,
`RunLocalApplication` и `WaitHTTPReady`. Для эфира достаточно двух локальных
процессов. Распределённая доставка, drain и Rust-агент идут следующими
этапами. [Ретро 17-го](STREAM-17-RETRO.md) · [План локального сценария](STREAM-15.md#куда-дальше)
