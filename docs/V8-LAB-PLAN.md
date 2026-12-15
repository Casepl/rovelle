# Rovelle V8 Lab: учебный план C++ и V8

- Статус: запланированное исследование; реализации пока нет.
- Дата: 2026-12-16.
- Рабочее имя: `rovelle-v8-lab/`.
- Связь: [ROADMAP](ROADMAP.md), [Live Linking](research/2026-12-16-live-linking.md),
  [DECISIONS](DECISIONS.md), [ARCHITECTURE](ARCHITECTURE.md).

## Цели и границы

Главная учебная цель — научиться читать и отлаживать исходники V8,
понимать лексические области видимости, представление функций и модулей,
управление памятью и оптимизацию исполнения. C++ изучается на естественных
задачах embedding, RAII, ownership, callback interfaces, thread affinity и
lifecycle, а не через искусственное переписывание других компонентов.

Практическая цель — получить evidence для гипотезы Rovelle Live Linker:
ограниченное совместимое обновление кода с устойчивой публичной ссылкой,
pinning операции к ревизии и откатом. V8 Lab не является заменой Node.js,
браузера, V8 или супервизора; native host не реализует автоматически Node API,
DOM, безопасность недоверенного JS или полную event loop semantics.

Существующие SSR generations и C++ supervisor остаются обязательными для
первого продукта. Native host — исследовательский инструмент. Только после
воспроизведённых результатов и design review можно менять архитектурные
решения. Встраивание V8 в production не планируется в рамках этого spike.

## Рабочее окружение

- Mac: определить архитектуру через `uname -m`, проверить Xcode command line
  tools и доступное место, не предполагать конкретный чип.
- C++20 для собственного host; требования закреплённого upstream V8 toolchain
  проверяются отдельно.
- V8: закрепить точный commit, depot_tools, GN args и зависимости; GN/Ninja
  для upstream сборки, CMake для отдельного lab host.
- `d8` для быстрых экспериментов, LLDB для C++/V8, VSCode по желанию.
- Начать с debug-friendly сборки; отдельная release-конфигурация для бенчмарков.
- Не включать V8 в git, не коммитить build outputs, не добавлять зависимость
  в root build и CI по умолчанию. Сначала opt-in локальная сборка.
- Инструкции и доступные flags проверять на выбранной версии V8; debug/internal
  API не являются стабильным production контрактом.

Первичные материалы (читать вместе с закреплённым исходным деревом):

- [Embedding V8](https://v8.dev/docs/embed)
- [Building V8](https://v8.dev/docs/build)
- [Using d8](https://v8.dev/docs/d8)
- [V8 source](https://github.com/v8/v8/tree/main/src)
- [ECMAScript Modules](https://tc39.es/ecma262/#sec-modules)

## Формат работы

Один checkpoint = один небольшой эксперимент и учебный результат.
До написания кода сформулировать вопрос и ожидаемое наблюдение. Затем
прочитать соответствующий участок upstream исходников, воспроизвести на
d8 или в host, написать тест и объяснить расхождение с гипотезой.

Каждый checkpoint сохраняет: задание, версии/команды, минимальный код,
ожидаемый и фактический результат, ограничения, ссылки на исходники
закреплённой версии и вывод для Live Linking. Отрицательный результат
считается полезным evidence. Не публиковать измерения без окружения,
конфигурации и воспроизводимой команды.

## Checkpoints

| ID | Вопрос | Эксперимент | Критерий завершения |
| --- | --- | --- | --- |
| V0 | Как собирается сам движок? | Определить host architecture; закрепить V8 commit, собрать d8, выполнить JS | Зафиксированы версии и рабочие команды; другой checkout воспроизводит smoke test |
| V1 | Кто владеет Isolate и Context? | C++ host: init platform/V8, create isolate/context, compile/run, обработать exception | Выполняется JS, ошибочный script даёт диагностику; ресурсы освобождаются в корректном порядке |
| V2 | Почему старый код продолжает работать? | Local/Global handles, две closure implementations, сброс root | Старые и новые ссылки дают разные результаты; освобождение исследовано без обещания немедленного GC |
| V3 | Как связываются ESM? | CompileModule, resolver callback, instantiate/evaluate, import/export fixtures | Воспроизводятся live binding, missing export, module identity; циклы отдельно |
| V4 | Как V8 оптимизирует код? | d8 bytecode и tracing, object shapes, inline cache, JIT/deopt | Есть baseline direct call vs dispatch и объяснение наблюдений по исходникам |
| V5 | Можно ли заменить реализацию без пересоздания потребителя? | Stable slots, immutable revision table, explicit operation context, CAS-independent rollback | Одна identity, 200→300→200; старая операция остаётся на своей ревизии |
| V6 | Как соединить это с Rovelle? | CAS artifacts, минимальный Rust JS adapter, Node и Chromium fixtures | AC1–AC8 из Live Linking пройдены либо документированы причины отказа |
| V7 | Нужен ли отдельный linker? | Сравнить standalone adapter, Rspack integration, native generation switch | Есть измерения, ограничения, решение continue / narrow / reject |

## V0–V2: первый учебный блок

### V0 — воспроизводимая сборка

Не начинаем с компилятора Rovelle или сложной архитектуры. Первое задание:
создать минимальный runbook, закрепить исходники и toolchain, собрать
`d8`, выполнить выражение и простой файл. Проверить debug symbols и
запуск под LLDB. Если полная сборка слишком тяжела для машины, сначала
изучить доступные совместимые dev builds либо Node/d8 эксперименты,
явно зафиксировав ограничения и не смешивая бинарники разных ABI.

### V1 — собственный JS host

Минимальная программа `main.cpp` выполняет JS и печатает результат 42.
Второй fixture намеренно выбрасывает exception, host возвращает ненулевой
код и понятную диагностику. Изучаем `v8::Platform`, `v8::Isolate`,
`v8::Context`, `HandleScope`, `TryCatch`, `MaybeLocal` и порядок
очистки. Сначала достаточно простого main; RAII abstractions вводим после
понимания ownership и требований к порядку shutdown.

### V2 — ссылки, замыкания и GC

Fixture: JS создаёт closure V1 с собственным count. C++ сохраняет
`v8::Global<v8::Function>`. Затем компилирует V2 с другим поведением,
сохраняет вторую ссылку, вызывает обе версии и подтверждает независимость
состояния. После сброса Global и прочих удерживающих roots исследует
достижимость через подходящие heap/debug diagnostics. Не считать, что
Reset синхронно уничтожает объект. Не сохранять Local за пределами его
HandleScope. Отдельно изучить thread affinity и доступ к isolate.

Начальные участки исходников: `src/api/`, `src/handles/`,
`src/execution/`, `src/parsing/`, `src/ast/`, `src/objects/`,
`src/heap/`. Имена внутренних классов и layout проверять по выбранному
commit, не полагаться на стабильность внутренних API.

## V3–V5: связанный код и горячее обновление

V3: читать ESM spec, `src/objects/source-text-module*` и resolver API.
Отдельно фиксировать семантику load/link/evaluate, live bindings,
namespace identity и циклы. Нативный ESM не предоставляет автоматическую
замену уже выданных ссылок. Цель не подменить внутренние Cells V8, а
понять контракт и построить собственный контролируемый уровень связи.

V4: читать `src/interpreter/`, `src/ic/`, `src/maglev/`,
`src/compiler/` и относящиеся к выбранной версии pipeline участки.
Сравнить direct call и stable dispatch в release build с warmup,
проверить типы/shape изменения и deoptimization. Debug traces служат
объяснению, а не production benchmark.

V5: минимальный host dispatch сначала без AST rewrite. Предлагаемый
учебный интерфейс (псевдокод, не V8 API):

```cpp
auto context = runtime.createContext();
context.prepare("r1", "model", "v1.js");
context.activate("r1");
auto calculate = context.bind("model", "calculate");
assert(calculate(100) == 200);
auto operation = context.pinActiveRevision();
context.prepare("r2", "model", "v2.js");
context.activate("r2");
assert(calculate(100) == 300);
assert(operation.call(calculate, 100) == 200);
context.activate("r1");
assert(calculate(100) == 200);
```

Контракт: публичный handle стабилен; operation context явно выбирает
ревизию; новый код не заменяет активный стек и не мутирует произвольные
старые closures. Сначала только чистые совместимые function exports.
Отклонять неподдерживаемые constructs и проверять, что неудачная prepare
не меняет active revision. Старый код удерживается до завершения leases.
Никакой гарантии отмены уже выполненных внешних эффектов.

## V6–V7: перенос в основной проект

Rust build kernel остаётся общим. Экспериментальный JS adapter использует
готовый parser/semantic frontend (SWC или Oxc — кандидаты), создаёт стабильные
ID и immutable CAS artifacts. Логика pinning и dispatch воспроизводится в
обычном Node.js и Chromium: C++ host не может сам менять V8 в чужом браузере.
Module Federation изучается на границах доменов, Rspack HMR — как dev baseline.
Для production сравнения отдельно измеряется обычная сборка и revision
switching.

Дальнейшие необязательные лаборатории: event loop/microtasks, async
callbacks, несколько isolates и многопоточность, snapshots, C ABI
интеграция с CAS. Не начинать их параллельно с первым экспериментом.

## Приоритет и критерий остановки

Первый активный product checkpoint остаётся Go control plane end-to-end
(см. ROADMAP); V0–V2 — ограниченный параллельный учебный блок. После V2
review: продолжить, уменьшить scope или отложить. V5 — локальная проверка
механизма, не замена product acceptance. V6–V7 планируются условно;
полноценный compiler, React integration, shared module state и production
hot patching требуют отдельного решения.

Результаты пока отсутствуют. Не добавлять V8 Lab в production release
или обещания v0.1.0, пока нет локального evidence и явного promotion.
