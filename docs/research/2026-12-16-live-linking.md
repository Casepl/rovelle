# Live Linking: обновление JS-модулей без перезагрузки

- Статус: `experiment-planned`
- Добавлено: `2026-12-16`
- Автор: обсуждение архитектуры Rovelle
- Первичный источник: внутренняя гипотеза из обсуждения V8, Rspack, HMR и Module Federation; внешние материалы ниже — направления для проверки, а не воспроизведённые результаты.
- Связанные части Rovelle: build kernel, CAS, release manifest, SDK, runtime generations, activation, rollback.

## Зачем мы это рассматриваем

Текущая архитектура гарантирует отсутствие перезапуска узла за счёт
переключения целых runtime generations. Браузер остаётся на своей ревизии до
навигации или reload. Это сознательные решения Q43–Q47 и Q90/Q94–Q96 в
[DECISIONS](../DECISIONS.md), разделы 9–12 [ARCHITECTURE](../ARCHITECTURE.md).

Следующий исследовательский вопрос: можем ли мы, контролируя сборку и
runtime, подготовить программу к безопасной замене отдельных модулей без
перезапуска Node.js-процесса и без перезагрузки браузерной страницы?

Рабочее название — Rovelle Live Linker. Это отдельный ограниченный spike,
а не замена базового плана Node.js SSR и не принятое архитектурное решение.

## Claims и основания

| ID | Утверждение | Тип | Основание | Ограничения |
|---|---|---|---|---|
| C1 | Нативные ESM live bindings не означают произвольную замену экземпляра модуля | `observation` | [ECMAScript Modules](https://tc39.es/ecma262/#sec-modules), [V8 source-text-module](https://github.com/v8/v8/blob/main/src/objects/source-text-module.cc) | Проверить на закреплённых версиях Node и Chromium |
| C2 | Обёртки модулей и кеш runtime позволяют добавлять фабрики, но старые ссылки и замыкания продолжают жить | `observation` | [Webpack HMR](https://webpack.js.org/concepts/hot-module-replacement/), [Rspack HMR](https://rspack.dev/guide/features/hmr) | Сгенерированный код зависит от конфигурации |
| C3 | Module Federation даёт границы независимой сборки и runtime-загрузку, но не миграцию произвольного JS heap | `observation` | [Module Federation runtime API](https://module-federation.io/guide/runtime/runtime-api.html) | Проверить загрузку новой версии remote и поведение старых ссылок |
| C4 | Стабильный слот может перенаправить будущие вызовы на новую реализацию | `design-principle` | Предлагаемый минимальный runtime | Не заменяет уже исполняющийся код; ограничивает доступ к raw implementation |
| C5 | Content-addressed modules позволяют переиспользовать неизменённые артефакты | `design-principle` | Текущие CAS-инварианты Rovelle | Изменение графа или ABI может потребовать пересборки других модулей |

Ссылки приведены как первичные материалы для будущего исследования;
локальное evidence пока отсутствует. Дополнительные аналоги: Erlang/OTP
code loading, JVM HotSwap, динамическая линковка C (GOT/PLT). Аналогии не
означают одинаковой семантики.

## Наши вопросы и возражения

- Что именно обновляем: байты, фабрику, экземпляр модуля, экспорт или
  состояние? Это разные операции.
- Можно ли сохранить семантику ESM: live bindings, TDZ, re-exports,
  циклы, порядок evaluation, top-level await и module namespace identity?
- Как не смешивать ревизии в одном запросе, включая продолжение после await?
- Как учитывать сохранённые ссылки, callbacks, классы, замыкания, таймеры,
  listeners, открытые соединения и необратимые side effects?
- Как меняется производительность из-за indirection, отказа от cross-module
  inlining и scope hoisting? Как V8 оптимизирует стабильные обёртки?
- Не проще ли оставить generation switching для большинства workloads?
- Может ли Rspack plugin реализовать этот контракт без собственного bundler?
  Нужно сравнить с отдельным linker, а не заранее отвергать Rspack.

## Гипотезы для Rovelle

| ID | Гипотеза | Ожидаемый эффект | Как опровергнуть |
|---|---|---|---|
| H1 | Подмножество JS-модулей можно связать через стабильные экспортные слоты | Старые потребители вызывают новую реализацию без повторной инициализации | Сохранённая публичная ссылка не переключается или нарушается контракт |
| H2 | Manifest с module ID и content hash позволяет доставить только недостающие объекты | Меньше повторно переданных байтов | Изменения хешей каскадируют по графу даже при неизменном контракте |
| H3 | Переключение immutable revision table и pinning операций дают согласованность | In-flight запросы используют старую ревизию, новые — новую | Один запрос наблюдает смесь ревизий после await |
| H4 | Явные ограничения и lifecycle hooks позволяют отказывать в небезопасных патчах | Не требуется универсальная миграция heap | Ошибочный патч активируется или rollback нарушает состояние |
| H5 | Издержки подхода измеримы и приемлемы хотя бы для части workload | Есть полезная production-стратегия помимо whole generation | Overhead, память или сложность превышают пользу относительно baseline |

## Предлагаемая архитектура

```text
source snapshot
  -> rovelle-build (ActionGraph, cache, executor)
  -> JS adapter / experimental rovelle-linker
  -> immutable module artifacts + revision manifest
  -> CAS / delivery / verify / prepare
  -> rovelle-sdk live runtime (Node.js / browser)
  -> activate revision / health / rollback / drain
```

`rovelle-build` остаётся общим build kernel, не JS-only bundler. Текущий Rust
планировщик работает с DAG build actions; циклический JS module graph нельзя
безусловно передавать туда как action graph. В дальнейшем SCC анализируются
отдельно или объединяются в build actions.

Предлагается использовать готовый parser и semantic analysis (кандидаты SWC
или Oxc), а собственными сделать module graph, stable symbols, rewrite
imports/exports, patch planning и контракт связывания. На первом этапе
не нужны собственный JS-парсер, JIT, минификатор и TS type checker.
Rspack используется как baseline и кандидат для интеграции; Module Federation
остаётся возможной границей независимо развёртываемых доменов, не обязательным
транспортом для каждого файла. Физические чанки и логические модули — разные
сущности.

### Модель данных (эскиз, не утверждённая схема)

- Module ID: стабильный логический идентификатор, не hash реализации.
- Module artifact: immutable code blob, dependencies по stable IDs,
  export contract, toolchain/adapter version, source map.
- Revision: immutable mapping module ID -> artifact hash + metadata.
- Active revision: единственный переключаемый указатель на подготовленную таблицу.
- Lease: удерживает таблицу и старые артефакты до завершения операций.
- Patch: разница manifest, base revision, target revision, required objects,
  affected modules, compatibility evidence; подписывается в рамках release policy.

Изменение только тела совместимой функции должно сохранять hash потребителя,
если линковщик не встраивал реализацию зависимости. При изменении контракта
пересчитывается затронутая область графа.

### Семантика вызова

Упрощённый исходник:

```js
import { calculate } from './model.js';
export const handle = (input) => calculate(input);
```

Концептуальный результат преобразования для ограниченного MVP:

```js
const model = runtime.bind('app/model');
export const handle = (input) => model.calculate(input);
```

Публичная функция-обёртка имеет стабильную identity и выбирает реализацию
из таблицы ревизии, закреплённой за операцией. Для первого опыта контекст
ревизии можно передавать явно; в Node позже исследовать AsyncLocalStorage,
в браузере — явный operation context. Глобальный lookup активной версии
при каждом вызове без pinning недостаточен для consistency после await.

```text
operation A (pinned r1) -> stable dispatch -> r1 implementation
activate(r2)            -> atomic table pointer switch
operation B (pinned r2) -> stable dispatch -> r2 implementation
operation A finishes    -> release r1 lease
```

Атомарность означает переключение таблицы внутри одного runtime, а не
глобальную атомарность всех браузеров и узлов. SSR фиксирует ревизию в
ответе; браузер может перейти на совместимую новую ревизию только после
собственной проверки и на согласованной границе операции. Не обещаем
одновременную активацию во всех клиентах.

### Lifecycle и ограничения

1. Prepare: получить manifest и недостающие CAS objects; проверить hash,
   signature, provenance, base revision и policy.
2. Validate: проверить экспортный контракт и поддерживаемые constructs.
3. Stage: создать новую таблицу и подготовить реализации без изменения
   текущей. MVP исключает необратимые top-level side effects.
4. Activate: переключить таблицу синхронно; новые операции закрепляются
   за новой ревизией, существующие продолжают старую.
5. Health: проверить выполнение нового кода; при ошибке переключить новые
   операции обратно. Уже выполненные side effects rollback не отменяет.
6. Drain/GC: сохранить старую ревизию до окончания leases и rollback window.

Внешнее состояние для MVP не мигрируется. Позже — versioned snapshot/restore
и явные hooks с требованиями к обратной совместимости или изоляции.
Невозможно гарантировать сохранение произвольных closures или class instances.

Предлагаемые уровни активации:
- L1: совместимые функции/модули внутри текущего процесса;
- L2: isolated worker или process для отдельного модуля;
- L3: существующая whole-application generation с warmup, switch и drain.

Fallback является явной policy: отказ, навигация/reload либо отдельная
generation, но не скрытая подмена посреди операции. Существующие решения
Rovelle остаются в силе, пока не выполнен promotion.

## Учебная лаборатория V8 на C++

Параллельный подготовительный трек: [V8 Lab learning plan](../V8-LAB-PLAN.md).
Он исследует embedding, scopes, closures, handles, ESM и JIT на закреплённой
версии V8; V5 проверяет versioned dispatch в native host. Это evidence для
следующего эксперимента в Node.js и Chromium, а не замена этих платформ или
существующего C++ supervisor. Базовые решения о generations сохраняются.

## Эксперимент

- Статус: запланирован, не выполнен.
- Минимальная реализация: небольшой JS/TS runtime и compiler adapter на Rust
  для ограниченного подмножества ESM. Сначала вручную созданные фабрики,
  затем AST rewrite. Использовать текущий C17 CAS/CLI для локальных
  артефактов; не ждать готового distributed control plane.
- Сценарий: shell с кнопкой и внешним счётчиком, consumer и model.
  V1 calculate(x) = x * 2; V2 calculate(x) = x * 3. Сохранить публичную
  ссылку, заполнить input, начать асинхронную операцию, подготовить V2
  из CAS, активировать, вызвать старый публичный handle, завершить
  операцию V1, затем rollback. Повторить в Node.js и Chromium.
- Scope MVP: синхронные именованные function exports, статические
  ациклические imports, без module-local mutable state и side effects,
  без eval, class exports, dynamic import, top-level await, re-exports.
  Асинхронность тестируется на уровне операции-потребителя, а не TLA.
  Неподдерживаемые constructs отклоняются с диагностикой.
- Контроль: direct ESM / обычный bundle; Rspack HMR для dev comparison;
  whole-generation switch для server baseline. Federation remote reload
  исследовать отдельным fixture. Не смешивать dev benchmark и production.
- Метрики: число изменённых и переданных объектов, фактические bytes
  (manifest/signature overhead отдельно), build/prepare/activate/rollback
  latency, throughput и p95/p99 вызовов, heap growth после 100 обновлений,
  потерянные и смешанные операции, browser navigation count, PID.
  Фиксировать версии toolchains, cold/warm runs и воспроизводимые команды.

### Acceptance criteria

| ID | Проверка | Ожидаемый результат |
|---|---|---|
| AC1 | Изменить только model | Изменённый код доставляется; consumer code hash прежний; неизменённые blobs не скачиваются |
| AC2 | Вызов ранее сохранённой публичной функции после активации | Та же identity; результат 300 вместо 200 при input=100 |
| AC3 | Заполненная форма/внешний счётчик | Не сбрасываются; нет browser reload; PID Node прежний |
| AC4 | Запустить A до активации, B после; A вызывает dependency после await | A использует только r1, B только r2; ноль потерянных операций |
| AC5 | Rollback на r1 | Новые вызовы возвращают 200; нет rebuild/reload |
| AC6 | Удалить export, подать неправильный hash/base revision или неподдерживаемый construct | Отказ до переключения; предыдущая таблица остаётся активной |
| AC7 | Повторить 100 циклов обновления/rollback | Нет необъяснимого удержания старых runtime implementations после завершения leases; измерения сохранены |
| AC8 | Изменить два взаимозависимых в DAG модуля одной ревизией | Потребитель не видит частично активированную таблицу |

Предварительные критерии поддержки: AC1–AC8 проходят; сравнение с baseline
показывает фактическую экономию доставки в однокомпонентном сценарии;
overhead опубликован. Численные performance budgets определяются после
baseline, до расширения эксперимента. Критерий отказа: нарушение
согласованности, невозможность надёжно отклонять несовместимые патчи или
неприемлемая сложность для выбранного workload.

### Следующие шаги после MVP

1. Отдельные fixtures для ESM cycles/live bindings и оценки семантики.
2. Stateful module lifecycle, class identity, callback cleanup.
3. React integration (сохранение совместимого state, границы remount);
   SSR revision coordination и immutable assets.
4. Rspack plugin vs standalone linker; Module Federation integration.
5. Production admission policy, signed patches, canary, observability,
   fault injection и нагрузочный тест. Не активировать непроверенный код.

## Результаты

Не получены. Здесь будут ссылки на fixtures, команды, измерения, traces,
хеши манифестов и отрицательные результаты.

## Решение

- Итог: `не принято`
- Причина: требуется evidence для ограниченного подмножества JS.
- Ссылка: [DECISIONS Q43–Q47, Q89–Q109](../DECISIONS.md),
  [ARCHITECTURE §§9–12](../ARCHITECTURE.md).
- Promotion: только после эксперимента и явного решения. Не менять текущий
  critical path; при успехе предложить opt-in L1 activation и пересмотреть
  применимость Q43, Q47, Q90, Q96. Не обещать universal hot reload.

## Журнал обсуждения

### 2026-12-16

Обсудили области видимости и замыкания V8, ESM live bindings, runtime
Webpack/Rspack, HMR, Module Federation и микрофронтенды. Сформулировали
гипотезу: Rovelle может объединить инкрементальную сборку, стабильные
символы, CAS и versioned live linking для безопасного обновления части
работающей программы. Вынесли в отдельный spike, не отменяя существующую
стратегию runtime generations.
