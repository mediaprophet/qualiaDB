# VibeScript Core Language — Version 0.1.2

- **Spec ID:** `WCTS-0050`
- **Version:** `0.1.2` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification *(conformance verified across `crates/vibe/` grammar, Puppeteer ABI, nomenclature, and sprint fixtures)*
- **Language Version:** `vibe-0.1` *(with Track B Puppeteer extensions; companion SDK & 0.2 REPL/Host contract: [`vibescript-abi-and-v02-contract-standard.md`](vibescript-abi-and-v02-contract-standard.md), `WCTS-0051`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `vibe-script@main`, `Aether`
  - **Implemented:** `vibe-0.1` lexer, parser, AST, type/effect checker, interpreter, optional `vibe-bc-0.1` bytecode VM, Track B Puppeteer grammar (`direction`, `cohort`, `wind_field`) and frozen ABI lowering (`crates/vibe/src/puppeteer/`), `STAGE-6:ACTUATE` (`cohort_envelope_actuate`) decoupled from `animation::legacy_compat` (`keyframe_blend`), and `N001–N007` nomenclature diagnostics (`crates/vibe/src/puppeteer/nomenclature.rs`).
  - **Proposed:** Complete `vibe-0.2` persistent REPL session contract (`WCTS-0051`) and full Zero-CSS native **Aether**/**Etalon** GPU UI layout lowering across all host shells.
- **Canonical Namespaces:** `https://ns.civics.au/vibescript/runtime#` (`vibe:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/hmc-index#` (`qhmc:`), `https://ns.civics.au/etalon/compute#` (`etalon:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0` ([`LICENSE`](../../../LICENSE), [`LICENSE-QUALIA`](../../../LICENSE-QUALIA)).

This document **is** the implementable core language specification. For the `#![no_std]` embedding SDK (`crates/vibescript-abi`), tooling descriptor (`vibescript-tooling-descriptor/1`), and `0.2` persistent session contract, see [`vibescript-abi-and-v02-contract-standard.md`](vibescript-abi-and-v02-contract-standard.md) (`WCTS-0051`).

Consult inputs incorporated here (not restated as competing specs):

| Source | What this document takes |
|---|---|
| `consult/20260815_codex.md` | Compact current grammar (may grow, versioned); generated capability bindings; no raw NQuin overlays; exact RDF 1.2 Turtle spellings; QApp stays declarative; effects, budgets, receipts; staged delivery |
| `consult/20260815_qapp-script-gemini.md` | Three-tier split (UI / interpreted DSL / compiled engine); document+graph DSL not a JS replacement; zero JIT (iOS); mobile FFI and edge profiles as *profiles*, not extra grammars |
| `consult/branding.md` | Vibe / VibeScript = language; Poet = human creative environment (UI/CLI) that hosts Vibe; Pulse = transport/events; Aura = ontology/schema |
| `consult/Rust Extensible Runtime Architecture.pdf` | Scripts call **capabilities**, never plugins. Sandboxed extensions = WASM components. Hardware/GPU/HSM/codecs = native child processes under Qualia, registered into the same capability table |

RFC 2119 words (`MUST`, `MUST NOT`, `SHOULD`, `MAY`) apply only in numbered normative sections.

---

## 0. What 0.1 is, and what it is not

**Vibe 0.1 is** a typed, capability-bounded, non-JIT interpreted **REPL language** for:

- reactive HCF cell formulas (Pure only);
- signed document/agent modules that query and transact on a graph snapshot;
- host event handlers (`on pulse…`, `on ui…`) that Poet (or any host) dispatches;
- **application support** — scripts that call Host families (`using LinearAlgebra;`, `capability.invoke("Family.method", {…})`) so Poet and other hosts can host apps, not only workshop cells.

**vibe-0.1 is the current dialect.** It MAY grow when humans need a better form; growth is versioned and documented (a dated revision of this document, or `vibe-0.2` when the dialect itself breaks). The **Host catalog grows**: `ALL_BOUND` / `capability.invoke("Family.method")` MAY gain new ids when they improve the app/REPL surface. Adding a Host id MUST NOT silently rewrite this document’s types or effect classes — grammar edits ship with a versioned dialect note.

**Human dialect (workshop).** Authors write `using Animation;`, `using LinearAlgebra;`, `cell score := …;`, `present lamp { color: #ff8800 }`, color literals, and catalog `Family.method()` calls. `capability.invoke("Family.method", {…})` remains the JNI/catalog spelling. Both are the same language; `using` is the lease, not a second grammar.

**Locale.** English keywords are always legal. Additional keyword locales are opt-in (`locale zh;`) and MUST round-trip on the AST (`Program.locales`).

**Vibe 0.1 is not** a general-purpose language, a JavaScript clone, a second Webizen VM opcode set, a replacement for `SlgOpcode`, or a surface that authors raw 48-byte Quin overlays. It MUST NOT grow a DOM or `eval`. Replacing JavaScript as Qualia’s *application* language is the product destination; 0.1 is the current dialect that destination builds on, not a denial of it. The matching wire is CBOR-LD (HCF), not JSON — Canonical AST in the table below.

A package that uses only this document’s grammar, types, effects, and the **0.1 binding profile** (§11) is a conforming 0.1 program. Later Host catalog ids (`LinearAlgebra.*`, `geom`, `audio`, `model`, `extension`) MUST NOT require a silent grammar rewrite. `vibe-host-0.1` is the **outcome** of incorporating existing engine libraries into that catalog — not a freeze of `ALL_BOUND`.

---

## 1. Artifacts (do not conflate)

| Artifact | Form | Role |
|---|---|---|
| Source | UTF-8 `.vibe` | Human-authored, hashed |
| Cell body | UTF-8 starting with `=` | Pure formula; only legal in an HCF/QApp cell, not in a `.vibe` module |
| Canonical AST | versioned nodes (later RDF/CBOR-LD) | Interchange / agents |
| Bytecode | `vibe-bc-0.1` (implemented) | Stack-based VM; binary encode/decode; optional fast path |
| Package manifest | later | Capabilities, profile, hashes, signature |

0.1 implementers MUST parse source → typed AST → evaluate. Bytecode (`vibe-bc-0.1`) is implemented as an optional execution path: `vibe::bytecode::compile` compiles a checked AST into a `Chunk`, `vibe::bytecode::Vm` executes it, and `vibe::bytecode::encode_chunk`/`decode_chunk` provide binary serialization. The bytecode VM supports arithmetic, comparison, logical operators, control flow (if/else, while, for, match), user-defined functions with proper local scoping, list/record construction and access, and host capability dispatch.

---

## 2. Source text and lexer

1. Source MUST be UTF-8. A leading U+FEFF BOM, if present, MUST be stripped and MUST NOT enter the source hash.
2. Newlines `LF` and `CRLF` are equivalent. Canonical hash form is LF-only.
3. Identifiers follow UAX #31 with XID_Continue classification. ASCII `[A-Za-z_][A-Za-z0-9_]*` is the base; Unicode identifiers are accepted subject to the T40 security policy (BiDi control rejection per CVE-2021-42574, homoglyph/confusable detection per TR39, mixed-script restriction, max 255 chars). Identifiers are normalized to NFC form.
4. Keywords (reserved & Track B Puppeteer declaration keywords):  
   `module` `import` `as` `prefix` `requires` `capability` `using` `locale` `fn` `async` `on` `let` `mut` `const` `cell` `present` `enum` `field` `material` `law` `direction` `aura` `pulse` `cohort` `wind_field` `if` `else` `for` `in` `while` `match` `return` `yield` `transaction` `await` `true` `false` `null` `effect` `pure` `hot` `cold`
5. Comments: `//` to end of line; `/* … */` non-nested. Comments are not tokens.
6. Strings: `"…"` with escapes `\\` `\"` `\n` `\r` `\t` `\u{XXXX}`. No interpolation in 0.1. No backtick strings in 0.1.
7. Integers: decimal digits, optional `_` separators, optional suffix `i32` `u32` `i64` `u64`. Unsuffixed integer is `i64`. Hex `0x…` is `u64` if unsuffixed.
8. Floats: require a `.` or exponent, optional suffix `f32` `f64`. Unsuffixed float is `f64`. `NaN` / infinities are not literals.
9. **IRI vs relational `<`:** an IRI token is `<` immediately followed by a non-whitespace character and consumed until the next unescaped `>`. Relational `<` `>` `<=` `>=` MUST be separated from both operands by whitespace. `a<b` is a parse error.
10. Prefixed names: `prefix:local` where `local` is `[A-Za-z_][A-Za-z0-9_.-]*`.
11. Blank nodes: `_:label`.
12. Query variables: `?` Identifier. Legal in any expression (type `Var`).
13. Triple term opener is the three-character sequence `<<(` ; closer `)>>`.  
    Reifying opener is `<<` not followed by `(` ; closer `>>`.

---

## 3. Grammar (normative)

Every fenced `vibe` example in **this** document MUST be accepted by this grammar. The EBNF block below is asserted byte-for-byte against `crates/vibe/grammar/vibe-0.1.ebnf` by `vibe::grammar::tests::ebnf_file_matches_vibescript_core_section_3`.

```ebnf
Program        ::= LocaleDecl* ModuleDecl? ImportDecl* PrefixDecl* (UsingDecl | RequiresDecl)* Item* ;
LocaleDecl     ::= 'locale' Identifier ';' ;
ModuleDecl     ::= 'module' (IRI | Identifier) ';' ;
ImportDecl     ::= 'import' StringLiteral ('as' Identifier)? ';' ;
PrefixDecl     ::= 'prefix' Identifier ':' IRI ';' ;
UsingDecl      ::= 'using' UsingSpec (',' UsingSpec)* ';' ;
UsingSpec      ::= Identifier ( '.' '{' Identifier (',' Identifier)* '}' )? ;
RequiresDecl   ::= 'requires' '[' CapList? ']' ';' ;
CapList        ::= CapSpec (',' CapSpec)* ;
CapSpec        ::= 'capability' '(' StringLiteral (',' NamedArg)* ')' ;

Item           ::= FunctionDecl | HookDecl | ConstDecl | CellDecl | PresentDecl
                 | BindDecl | EnumDecl | FieldDecl | MaterialDecl | LawDecl
                 | DirectionDecl | CohortDecl | WindFieldDecl | Statement ;
BindDecl       ::= 'bind' Expression '<->' Expression
                   ('using' Identifier '[' Expression ',' Expression ']')?
                   ('resolve' Identifier)? ';' ;
CellDecl       ::= EffectClass? 'cell' Identifier ParamList? ('when' Expression)? (':=' | '=') Expression ';' ;
PresentDecl    ::= 'present' Identifier '{' PresentProp* '}' ;
DirectionDecl  ::= 'direction' ('aura' | 'pulse')? Identifier '{' (NamedArg (',' | ';')?)* '}' ';'? ;
CohortDecl     ::= 'cohort' Identifier '{' (NamedArg (',' | ';')?)* '}' ';'? ;
WindFieldDecl  ::= 'wind_field' Identifier '{' (NamedArg (',' | ';')?)* '}' ';'? ;
ConstDecl      ::= 'const' Identifier (':' Type)? '=' Expression ';' ;
FunctionDecl   ::= EffectClass? 'async'? 'fn' Identifier '(' Params? ')'
                   BudgetClause? ('->' Type)? Block ;
HookDecl       ::= 'on' EventPath '(' Params? ')' BudgetClause? ('->' Type)? Block ;
EventPath      ::= Identifier (':' Identifier)* ;
EffectClass    ::= 'pure' | 'hot' | 'cold' | 'async' | 'effect' ;
BudgetClause   ::= 'budget' '(' NamedArg (',' NamedArg)* ')' ;

Params         ::= Param (',' Param)* ;
Param          ::= Identifier ':' Type ;
NamedArg       ::= Identifier ':' Expression ;

Statement      ::= LetStmt | AssignStmt | IfStmt | ForStmt | WhileStmt
                 | MatchStmt | ReturnStmt | YieldStmt | TransactionStmt
                 | EffectStmt | Expression ';' ;
LetStmt        ::= 'let' 'mut'? Identifier (':' Type)? ('=' Expression)? ';' ;
AssignStmt     ::= PostfixExpr '=' Expression ';' ;
IfStmt         ::= 'if' Expression Block ('else' (IfStmt | Block))? ;
ForStmt        ::= 'for' Identifier 'in' Expression Block ;
WhileStmt      ::= 'while' Expression Block ;
MatchStmt      ::= 'match' Expression '{' MatchArm* '}' ;
MatchArm       ::= Pattern '=>' (Block | (Expression ',')) ;
ReturnStmt     ::= 'return' Expression? ';' ;
YieldStmt      ::= 'yield' Expression? ';' ;
TransactionStmt::= 'transaction' ('(' NamedArg (',' NamedArg)* ')')? Block ;
EffectStmt     ::= 'effect' Expression ';' ;
Block          ::= '{' Statement* '}' ;

(* Cell host only — not part of Program *)
CellBody       ::= '=' Expression ;

Expression     ::= Pipeline ;
Pipeline       ::= TweenExpr ('|>' TweenExpr)* ;
TweenExpr      ::= LogicalOr ('~' LogicalOr 'over' LogicalOr
                   (('ease' Identifier) | ('spring' '(' NamedArg* ')'))? )? ;
LogicalOr      ::= LogicalAnd ('||' LogicalAnd)* ;
LogicalAnd     ::= Equality ('&&' Equality)* ;
Equality       ::= Relational (('==' | '!=') Relational)* ;
Relational     ::= Additive (('<' | '<=' | '>' | '>=') Additive)* ;
Additive       ::= Multiplicative (('+' | '-') Multiplicative)* ;
Multiplicative ::= Unary (('*' | '/' | '%') Unary)* ;
Unary          ::= ('!' | '-' | '+' | 'await')? PostfixExpr ;
PostfixExpr    ::= Primary ('.' Identifier | '(' Args? ')' | '[' Expression ']' | '?')* ;
Args           ::= Arg (',' Arg)* ;
Arg            ::= (Identifier ':')? Expression ;

Primary        ::= Literal | Identifier | QueryVar | IRI | PrefixedName
                 | BlankNode | TripleTerm | ReifiedTerm
                 | ListLiteral | RecordLiteral | LambdaExpr | IfExpr | GraphQuery | Modal
                 | ColorLit | QuantityLit | '(' Expression ')' ;

IfExpr         ::= 'if' Expression '{' Expression '}' 'else' (IfExpr | ('{' Expression '}')) ;
LambdaExpr     ::= '|' (Identifier (',' Identifier)*)? '|' Expression ;
GraphQuery     ::= 'graph?' 'ask'? '{' Expression* '}' ;
Modal          ::= ('obligate' | 'permit' | 'forbid' | 'knows' | 'believes'
                 | 'always' | 'eventually') '{' Expression '}' ;
PrefixedName   ::= Identifier ':' (Identifier | IntegerLiteral) ;
ColorLit       ::= '#' HexDigits ;
QuantityLit    ::= (IntegerLiteral | FloatLiteral) UnitSuffix ;

Literal        ::= StringLiteral | IntegerLiteral | FloatLiteral
                 | 'true' | 'false' | 'null' ;
ListLiteral    ::= '[' (Expression (',' Expression)*)? ']' ;
RecordLiteral  ::= '{' (NamedArg (',' NamedArg)*)? '}' ;

TripleTerm     ::= '<<(' Subject Predicate Object ')>>' ;
ReifiedTerm    ::= '<<' Subject Predicate Object '~' Reifier '>>' ;
Subject        ::= IRI | PrefixedName | BlankNode | TripleTerm | Identifier | QueryVar ;
Predicate      ::= IRI | PrefixedName | Identifier ;
Object         ::= Subject | Literal ;
Reifier        ::= IRI | PrefixedName | BlankNode | Identifier ;

Type           ::= TypeName ('<' Type (',' Type)* '>')? ;
TypeName       ::= 'i32' | 'u32' | 'i64' | 'u64' | 'f32' | 'f64'
                 | 'bool' | 'string' | 'bytes'
                 | 'Iri' | 'BlankNode' | 'Did' | 'Hash' | 'Var'
                 | 'Literal' | 'TripleTerm' | 'Reifier' | 'Quin' | 'QuinRef'
                 | 'AssetRef' | 'TensorRef' | 'GeometryRef'
                 | 'Option' | 'Result' | 'List' | 'Record'
                 | 'Receipt' | 'Stream' | 'Future' | Identifier ;

Pattern        ::= '_' | Identifier | Literal | 'Ok' '(' Pattern ')'
                 | 'Err' '(' Pattern ')' | 'Some' '(' Pattern ')' | 'None' ;
```

### 3.1 Loop bound rule

A `for` or `while` that the type checker cannot prove bounded MUST be rejected. A loop is bounded if:

- the iterated value has type `List<T>` with a static or `budget` cardinality cap; or
- the iterator is produced by a binding that declares a max length (e.g. `graph.query(…, take: 64)`); or
- a `budget(steps: N)` on the enclosing function/hook remains the hard cap.

Unbounded recursion is forbidden. Maximum call depth default is 64.

---

## 4. Types

| Type | Notes |
|---|---|
| `i32` `u32` `i64` `u64` `f32` `f64` `bool` | Overflow on signed/unsigned integer ops is an evaluation error, not wrap, unless the binding documents wrap. Division by zero is an error. `f64` NaN comparisons are false. |
| `string` `bytes` | UTF-8 / raw. Length counts against workspace budget. |
| `Iri` `BlankNode` `Did` `Hash` | Distinct. A `u64` hash is **not** an `Iri`. |
| `Literal` | RDF literal (value + optional datatype/lang). |
| `TripleTerm` | RDF 1.2 triple term. Unasserted until committed. |
| `Reifier` | IRI/blank of a reifying triple. |
| `Var` | Query variable. |
| `Quin` | Sealed 48-byte statement produced **only** by `quin.statement` / host constructors. |
| `QuinRef` `AssetRef` `TensorRef` `GeometryRef` | Opaque handles. Dense media MUST NOT be copied into ordinary values. |
| `Option<T>` `Result<T,E>` | `?` unwraps `Err`/`None` as an early return of the enclosing `Result`. |
| `List<T>` | Bounded. Default max 4096 elements unless budget says less. |
| `Record` | Closed at type-check when a shape is known; otherwise a bounded map. |
| `Receipt<T>` | Result of an external effect. |
| `Stream<T>` `Future<T>` | Only in `async` functions or `AsyncRequired` hooks. |

JavaScript hosts MUST carry `u64` / `Hash` / Quin field values as strings or BigInt, never IEEE-754 `Number`.

---

## 5. Effects

Every function and hook has exactly one effect class:

| Class | Keyword | May do | Must not do |
|---|---|---|---|
| Pure | `pure` (default for cells and `const`) | Compute on values/snapshots | Graph write, I/O, time, entropy, devices, models |
| Hot | `hot` | Zero-heap work on caller buffers | Allocate, I/O, query the live graph |
| Cold | `cold` | Bounded workspace allocation | Network, credentials, unbounded query |
| Async | `async` | Jobs, streams, `await` | Block the UI tick |
| External | `effect` | Graph commit, pulse publish, UI mutate, extension call | Anything undeclared in `requires` |

Effect is inferred if omitted: a body that only uses Pure bindings is Pure; any `graph.stage` / `pulse.*` / `effect` statement raises it to External. A Pure cell that would infer External MUST be rejected.

`on tick` handlers, if present, MUST be `hot` and MUST NOT query the graph or allocate.

---

## 6. Evaluation and reactivity

1. A hook sees one immutable **graph revision** (snapshot) for the duration of the call.
2. `transaction { … }` stages assertions/retractions, then atomically: datatype check → shape (`aura`) → deontic/sensitivity/capability → seal Quins → commit or reject with no partial writes.
3. Successful commit returns `Receipt<GraphCommit>` and emits a deterministic graph-change pulse.
4. Reactive cells recompute when a declared dependency (explicit `graph.query` / cell refs) changes. Cycles MUST be detected and fail the cell.
5. `time.unix()` is External (or forbidden in Pure). Replay uses the receipt’s recorded clock.

---

## 7. RDF 1.2 and Quin

### 7.1 RDF 1.2 (exact Turtle 1.2 spellings)

- Triple term: `<<( s p o )>>` — unasserted proposition.
- Reifying triple: `<< s p o ~ reifier >>` — RDF 1.2 explicit reifier.

Vibe MUST NOT call any other spelling “RDF 1.2”. Older `<< id | s p o >>` is illegal.

Asserted vs unasserted: a term is data until `graph.stage` / `graph.commit` inside a transaction.

### 7.2 Quin (implemented ABI, not a source literal)

The live `NQuin` is six `u64` fields: `subject`, `predicate`, `object`, `context`, `metadata`, `parity`.

Vibe 0.1 MUST NOT offer a source literal that pretends the fifth field is provenance or lets scripts write `parity`.

```vibe
let q: Quin = quin.statement(
    subject: subj,
    predicate: pred,
    object: obj,
    context: ctx
)?;
```

The host seals parity and metadata. Scripts MAY read `q.subject` etc. as `u64` **only** through typed accessors that do not expose overlay mutation.

Provenance is a graph/receipt: source content hash, UTF-8 byte span, principal DID, transform, confidence — not a fifth Quin field.

---

## 8. Modules, capabilities, authority

```vibe
module <https://qualiadb.org/modules/example>;
import "vibe:0.1/graph" as graph;
prefix q: <https://qualiadb.org/schema/>;
requires [
    capability("graph.read", context: q:default),
    capability("graph.write", context: q:default),
    capability("aura.validate")
];
```

1. A module with no `requires` has **no** ambient authority: no filesystem, network, clock, graph write, model, or extension.
2. The host supplies only granted imports. Missing required capability ⇒ load-time error.
3. QApps stay **declarative**. A QApp MAY reference a signed Vibe package by content hash. It MUST NOT embed effectful source as anonymous document strings.
4. Inline HCF `<q-cell>` bodies are `CellBody` and MUST type-check as Pure.
5. Extensions (WASM component or native child process) appear only as new capability IDs in the registry. They never add keywords.

Capability IDs are strings matching existing Qualia families where possible (`graph.read`, `aura.validate`, `pulse.publish`, `logic.deontic.evaluate`). Maturity (`stable` / `partial` / `experimental` / `fail-closed`) comes from `CAPABILITY_DESCRIPTORS` and per-op manifests — not from this grammar.

---

## 9. Diagnostics

Every reject MUST produce:

- stable code (`E001` parse, `E100` type, `E200` effect, `E300` capability, `E400` budget, `E500` policy);
- primary UTF-8 byte span;
- optional notes and a safe fix that MUST NOT add authority.

---

## 10. Runtime profiles (0.1)

| Profile | Host | Poet mode | 0.1 obligation |
|---|---|---|---|
| `native-desktop` | **Aether** native / Webizen Desktop | AST interpreter in-process | Required |
| `wasm32` | Browser / studio wasm | same interpreter, `wasm32-unknown-unknown` | Required |
| `native-mobile` | iOS/Android FFI | same, **no JIT** | Source-compatible; crate feature later |
| `edge` | stripped host | subset: Pure + declared `pulse` | Not claimed until measured |

`qualia-core-db` is `std`. 0.1 MUST NOT claim `no_std` or “&lt;2MB Micro-Poet” (the `#![no_std]` ABI boundary lives in `crates/vibescript-abi`, `WCTS-0051`).

Etalon revision, AVX-512, raw sockets, and Bao/HMC v2 are **not** language semantics.

Canonical 10D extension is **`.10d`**. Spec prose that says `.d10` is non-normative alias only.

---

## 11. Binding profile 0.1 (minimum to implement)

These are **library functions**, not grammar. Hosts MUST implement the ones marked required on `native-desktop` and `wasm32` before claiming 0.1.

| Binding | Effect | Required | Notes |
|---|---|---|---|
| `math.abs` `math.min` `math.max` `math.clamp` | Pure | yes | i64/f64 overloads |
| `math.sqrt` `math.sin` `math.cos` `math.tan` | Pure | yes | f64 only |
| `math.exp` `math.log` `math.log10` | Pure | yes | natural log and base-10 |
| `math.pow` `math.atan` `math.atan2` | Pure | yes | power and inverse trig |
| `math.floor` `math.ceil` `math.round` | Pure | yes | i64/f64 overloads |
| `time.unix()` | External | no | forbidden in Pure cells |
| `rdf.triple(s,p,o)` | Pure | yes | builds `TripleTerm` |
| `rdf.reify(term, reifier)` | Pure | yes | |
| `quin.statement(…)` | Pure (seal is host) | yes | fail if host cannot seal |
| `graph.snapshot()` | Pure | yes | current revision handle |
| `graph.query(s,p,o, take: n)` | Pure | yes | `s`/`p`/`o` may be `Var`; MUST take `take` |
| `graph.stage(term)` | External | yes | only in `transaction` |
| `graph.commit()` | External | yes | only in `transaction`; returns `Receipt` |
| `aura.validate(node, shape)` | Pure | yes | SHACL subset actually implemented |
| `pulse.publish(topic, parcel)` | External | yes | destination allowlisted |
| `capability.resolve(id)` | Pure | yes | inspect registry; no invoke |
| `capability.invoke(id, args)` | External | no | 0.1 MAY omit; if present, still gated |

> **Note on Time Bindings (0.1 vs Post-0.1):** `time.unix() -> i64` (seconds) is the 0.1 binding. Structured `Instant`, `time.unix_nanos`, and `time.monotonic_nanos` are post-0.1 (per the decisions register X6 and vibe-design to-do T19).

Logic, geometry, inference, vision, audio, and extension codecs are **out of 0.1** except as later `capability.invoke` IDs. Linear algebra for apps is a first-class post-0.1 Host family (§11.5).

### 11.1 Cosmic coordinate bindings (OCS)

The Omniversal Coordinate System (OCS) bindings expose the `vibe::cosmic` library via `capability.invoke` IDs in the `Cosmic.*` namespace. These are post-0.1 extensions available on `native-desktop` targets.

| Binding | Effect | Input | Output |
|---|---|---|---|
| `Cosmic.geodetic_to_ecef` | Pure | `{ lat_deg, lon_deg, alt_m }` | `{ x, y, z }` |
| `Cosmic.ecef_to_geodetic` | Pure | `{ x, y, z }` | `{ lat_deg, lon_deg, alt_m }` |
| `Cosmic.ecef_to_enu` | Pure | `{ x, y, z, ref_lat_deg, ref_lon_deg, ref_alt_m }` | `{ east, north, up }` |
| `Cosmic.enu_to_ecef` | Pure | `{ east, north, up, ref_lat_deg, ref_lon_deg, ref_alt_m }` | `{ x, y, z }` |
| `Cosmic.geodetic_distance` | Pure | `{ lat_deg, lon_deg, lat2_deg, lon2_deg }` | `f64` (meters) |
| `Cosmic.body_profile` | Pure | `{ name: string }` | `{ name, class, equatorial_radius_m, mass_kg, rotation_period_s }` |
| `Cosmic.surface_gravity` | Pure | `{ name: string }` | `f64` (m/s²) |
| `Cosmic.flrw_distance` | Pure | `{ z: f64 }` | `f64` (meters, comoving) |
| `Cosmic.flrw_redshift` | Pure | `{ a_emit: f64 }` | `f64` (redshift z) |
| `Cosmic.flrw_hubble_velocity` | Pure | `{ distance_m: f64 }` | `f64` (m/s) |
| `Cosmic.stardate_to_gregorian` | Pure | `{ stardate: f64 }` | `f64` (Gregorian year) |
| `Cosmic.warp_velocity` | Pure | `{ warp: f64, scale: "tos"\|"tng" }` | `f64` (m/s) |
| `Cosmic.cochrane_units` | Pure | `{ warp: f64, scale: "tos"\|"tng" }` | `f64` (cochranes) |
| `Cosmic.atmosphere_pressure` | Pure | `{ body: string, altitude_m: f64 }` | `f64` (Pa) |
| `Cosmic.atmosphere_temperature` | Pure | `{ body: string, altitude_m: f64 }` | `f64` (K) |
| `Cosmic.magnetosphere_field` | Pure | `{ body: string, distance_m: f64, body_radius_m: f64 }` | `f64` (T) |
| `Cosmic.scale_factor` | Pure | `{ from_level: string, to_level: string }` | `f64` |
| `Cosmic.compton_wavelength` | Pure | `{ particle: "electron"\|"proton" }` | `f64` (meters) |
| `Cosmic.de_broglie_wavelength` | Pure | `{ particle: string, velocity_m_s: f64 }` | `f64` (meters) |
| `Cosmic.usri_parse` | Pure | `{ uri: string }` | `Record` (parsed USRI) |

**Scale-Hierarchy Reconciliation (`L0–L6` vs. OCS `L-2..L12`):** `Cosmic.scale_factor` computes astrophysical scale ratios across OCS spans `L-2` through `L12` (Planck scale through cosmological horizon). Separately, `.qap`, `yaml-ld-q42` v2.1 (`WCTS-0013`), and `.10d` v2 (`WCTS-0014`) manifests declare the canonical **7-Layer Multi-Scale Computational Hierarchy `L0–L6`** (where `L6 = L6QuantumPhysics` covering quantum dynamics, quantum physics, and quantum chemistry). Authors MUST NOT conflate OCS cosmological exponents (`L-2..L12`) with manifest computational-layer tags (`L0–L6`).

### 11.2 Computational economics bindings

Post-0.1 extensions exposing the `specialized_libs::computational_economics` backend via `capability.invoke` IDs in the `Econ.*` namespace. Available on `native-desktop` and `wasm32` (with `wasm-scientific` feature).

| Binding | Effect | Input | Output |
|---|---|---|---|
| `Econ.capm_expected_return` | Pure | `{ risk_free, beta, market_return }` | `f64` |
| `Econ.capm_beta` | Pure | `{ asset_returns: [f64], market_returns: [f64] }` | `f64` |
| `Econ.gordon_growth_price` | Pure | `{ dividend, growth_rate, discount_rate }` | `f64` |
| `Econ.multi_period_ddm` | Pure | `{ dividends: [f64], terminal_price, discount_rate }` | `f64` |
| `Econ.ccapm_equity_premium` | Pure | `{ gamma, consumption_growth }` | `f64` |
| `Econ.lucas_asset_price` | Pure | `{ dividend_paths: [f64], consumption_paths: [f64], n_paths, n_periods, beta, gamma }` | `f64` |
| `Econ.black_scholes` | Pure | `{ spot, strike, rate, vol, time, kind: "call"\|"put", dividend_yield }` | `{ price, delta, gamma, vega, theta, rho }` |
| `Econ.binomial_option` | Pure | `{ spot, strike, rate, vol, time, steps, kind, style: "european"\|"american", dividend_yield }` | `f64` |
| `Econ.put_call_parity` | Pure | `{ spot, strike, rate, time, dividend_yield }` | `{ call, put }` |
| `Econ.prospect_value` | Pure | `{ x, alpha, beta, lambda }` | `f64` |
| `Econ.probability_weight` | Pure | `{ p, gamma }` | `f64` |
| `Econ.hyperbolic_discount` | Pure | `{ t, beta, delta }` | `f64` |
| `Econ.endowment_effect_wta` | Pure | `{ wtp, lambda }` | `f64` |
| `Econ.present_biased_utility` | Pure | `{ utilities: [f64], beta, delta }` | `f64` |
| `Econ.reference_dependent_utility` | Pure | `{ x, reference, alpha, beta, lambda }` | `f64` |
| `Econ.mixed_nash_2x2` | Pure | `{ row_payoffs: [f64], col_payoffs: [f64] }` | `{ p1, p2, q1, q2 }` |
| `Econ.cournot_duopoly` | Pure | `{ a, b, c1, c2 }` | `{ q1, q2, price }` |
| `Econ.bertrand_duopoly` | Pure | `{ c1, c2 }` | `{ p1, p2 }` |
| `Econ.bertrand_with_demand` | Pure | `{ demand_intercept, demand_slope, cost_1, cost_2 }` | `{ price, quantity }` |
| `Econ.stackelberg_duopoly` | Pure | `{ a, b, c1, c2 }` | `{ q1, q2, price }` |
| `Econ.pure_nash_equilibria` | Pure | `{ payoff_row: [f64], payoff_col: [f64], n_row, n_col }` | `{ equilibria: [{row, col}], count }` |
| `Econ.repeated_game_payoff` | Pure | `{ stage_payoffs: [f64], discount, n_rounds }` | `f64` |
| `Econ.solow_steady_state` | Pure | `{ s, alpha, delta, n, g }` | `{ k_star, y_star }` |
| `Econ.olg_steady_state` | Pure | `{ alpha, beta, n_pop_growth }` | `{ k_star, c_star }` |
| `Econ.ramsey_steady_state` | Pure | `{ alpha, beta, delta }` | `f64` |
| `Econ.ramsey_euler_residual` | Pure | `{ capital, capital_next, beta, alpha, delta, sigma }` | `f64` |
| `Econ.new_keynesian_solve` | Pure | `{ r_prev, beta, kappa, sigma, phi_pi, phi_y, rho_r, r_nat }` | `{ output_gap, inflation, interest_rate }` |
| `Econ.gini_coefficient` | Pure | `{ incomes: [f64] }` | `f64` |
| `Econ.lorenz_curve` | Pure | `{ incomes: [f64] }` | `{ lorenz_points: [f64], count }` |
| `Econ.atkinson_inequality` | Pure | `{ incomes: [f64], epsilon }` | `f64` |
| `Econ.headcount_poverty` | Pure | `{ incomes: [f64], poverty_line }` | `{ headcount, poverty_rate }` |
| `Econ.poverty_gap` | Pure | `{ incomes: [f64], poverty_line }` | `f64` |
| `Econ.utilitarian_welfare` | Pure | `{ utilities: [f64] }` | `f64` |
| `Econ.rawlsian_welfare` | Pure | `{ utilities: [f64] }` | `f64` |
| `Econ.nash_welfare` | Pure | `{ utilities: [f64] }` | `f64` |
| `Econ.npv` | Pure | `{ benefits: [f64], costs: [f64], discount_rate, n_periods }` | `f64` |
| `Econ.distributional_npv` | Pure | `{ benefits: [f64], costs: [f64], weights: [f64], discount_rate, n_periods }` | `{ weighted_npv, unweighted_npv, assumptions }` |
| `Econ.mean_return` | Pure | `{ returns: [f64] }` | `f64` |
| `Econ.sample_variance` | Pure | `{ returns: [f64] }` | `f64` |
| `Econ.portfolio_returns` | Pure | `{ asset_returns: [f64], weights: [f64], n_periods, n_assets }` | `{ portfolio_returns: [f64], count }` |
| `Econ.covariance_matrix` | Pure | `{ returns: [f64], n_periods, n_assets }` | `{ covariance: [f64], n_assets }` |
| `Econ.portfolio_variance` | Pure | `{ weights: [f64], covariance: [f64], n_assets }` | `f64` |
| `Econ.max_drawdown` | Pure | `{ returns: [f64] }` | `f64` |
| `Econ.historical_var` | Pure | `{ returns: [f64], confidence }` | `f64` |
| `Econ.historical_cvar` | Pure | `{ returns: [f64], confidence }` | `f64` |
| `Econ.gaussian_var` | Pure | `{ mean, std_dev, confidence }` | `f64` |
| `Econ.simple_returns` | Pure | `{ prices: [f64] }` | `{ returns: [f64], count }` |
| `Econ.log_returns` | Pure | `{ prices: [f64] }` | `{ returns: [f64], count }` |
| `Econ.cumulative_wealth` | Pure | `{ returns: [f64] }` | `{ wealth: [f64], count }` |
| `Econ.drawdown` | Pure | `{ wealth: [f64] }` | `{ drawdown: [f64], count }` |
| `Econ.rolling_mean` | Pure | `{ values: [f64], window }` | `{ rolling_mean: [f64], count }` |
| `Econ.rolling_variance` | Pure | `{ values: [f64], window }` | `{ rolling_variance: [f64], count }` |
| `Econ.autocorrelation` | Pure | `{ values: [f64], lag }` | `f64` |
| `Econ.cross_correlation` | Pure | `{ a: [f64], b: [f64], lag }` | `f64` |
| `Econ.gbm_simulate` | Pure | `{ s0, mu, sigma, dt, n_steps, seed }` | `{ path: [f64] }` |
| `Econ.stress_scenario` | Pure | `{ returns: [f64], shock }` | `{ stressed_returns: [f64], count }` |
| `Econ.block_bootstrap` | Pure | `{ returns: [f64], block_size, n_resamples, seed }` | `{ bootstrap_means: [f64] }` |
| `Econ.interpolate_zero_rate` | Pure | `{ maturities: [f64], rates: [f64], target_maturity }` | `{ zero_rate }` |
| `Econ.discount_factor` | Pure | `{ maturities: [f64], rates: [f64], target_maturity, compounding_per_year }` | `{ discount_factor }` |
| `Econ.forward_rate` | Pure | `{ maturities: [f64], rates: [f64], t1, t2, compounding_per_year }` | `{ forward_rate }` |
| `Econ.par_yield` | Pure | `{ maturities: [f64], rates: [f64], target_maturity, compounding_per_year }` | `{ par_yield }` |
| `Econ.gravity_flow` | Pure | `{ mass_1, mass_2, distance, alpha, beta, gamma }` | `{ flow }` |
| `Econ.total_transport_cost` | Pure | `{ flows: [f64], distances: [f64], n }` | `{ total_cost }` |
| `Econ.morans_i` | Pure | `{ values: [f64], weights: [f64], n }` | `{ morans_i }` |
| `Econ.nearest_facility` | Pure | `{ demands: [f64], facilities: [f64], n_demands, n_facilities }` | `{ assignments: [u64] }` |
| `Econ.transfer_payment` | Pure | `{ base, income, threshold, phaseout_rate }` | `{ transfer }` |
| `Econ.fiscal_multiplier` | Pure | `{ initial_spending, mpc, leakage_rate }` | `{ gdp_impact }` |
| `Econ.laffer_curve` | Pure | `{ tax_rate, tax_base, elasticity }` | `{ revenue }` |
| `Econ.progressive_tax` | Pure | `{ thresholds: [f64], rates: [f64], income }` | `{ tax_per_bracket: [f64], total_tax, effective_rate }` |
| `Econ.check_ir` | Pure | `{ valuations: [f64], payments: [f64] }` | `{ individually_rational }` |
| `Econ.check_budget_balance` | Pure | `{ payments: [f64] }` | `{ is_balanced, net_transfer }` |
| `Econ.vcg_payment` | Pure | `{ valuations: [f64] }` | `{ payments: [f64], total_revenue }` |
| `Econ.strategy_proofness` | Pure | `{ valuations: [f64], allocation: [bool], payments: [f64] }` | `{ strategy_proof }` |
| `Econ.validate_transition_matrix` | Pure | `{ matrix: [f64], n }` | `{ valid }` |
| `Econ.transition_probability` | Pure | `{ matrix: [f64], n, from, to }` | `{ probability }` |
| `Econ.expected_holding_time` | Pure | `{ matrix: [f64], n, state }` | `{ holding_time }` |
| `Econ.stationary_distribution` | Pure | `{ matrix: [f64], n, max_iter, tolerance }` | `{ distribution: [f64] }` |
| `Econ.simulate_chain` | Pure | `{ matrix: [f64], n, start, n_steps, seed }` | `{ path: [u64] }` |
| `Econ.mean_first_passage` | Pure | `{ matrix: [f64], n, target, max_iter, tolerance }` | `{ first_passage_times: [f64] }` |
| `Econ.labor_supply` | Pure | `{ wage, time_endowment, non_labor_income, alpha }` | `{ labor, consumption }` |
| `Econ.household_production_ces` | Pure | `{ time, goods, alpha, rho }` | `{ output }` |
| `Econ.efficiency_units` | Pure | `{ raw_labor, human_capital }` | `f64` |
| `Econ.social_cost_of_carbon` | Pure | `{ emissions_tons, damage_per_ton }` | `f64` |
| `Econ.pollution_damage` | Pure | `{ emissions, damage_coeff }` | `f64` |
| `Econ.marginal_damage` | Pure | `{ emissions, damage_coeff }` | `f64` |
| `Econ.optimal_pollution` | Pure | `{ baseline_emissions, abatement_coeff, damage_coeff }` | `f64` |
| `Econ.optimal_abatement` | Pure | `{ baseline_emissions, abatement_coeff, damage_coeff }` | `f64` |
| `Econ.abatement_net_benefit` | Pure | `{ baseline_emissions, actual_emissions, abatement_coeff, damage_coeff }` | `f64` |
| `Econ.bellman_update` | Pure | `{ rewards: [f64], transitions: [f64], discount, values: [f64], n_states, n_actions, state }` | `f64` |
| `Econ.value_iteration` | Pure | `{ rewards: [f64], transitions: [f64], discount, n_states, n_actions, max_iter, tolerance }` | `{ values: [f64], policy: [u64] }` |
| `Econ.malfeasance_delta` | Pure | `{ capital_allocated, delivered, inverted }` | `{ capital_allocated, delivered_utility, delta, governance_yield_inverted }` |
| `Econ.narrative_divergence` | Pure | — | `{ status }` (requires NquinVector structs) |
| `Econ.ols` | Pure | `{ x: [f64], y: [f64], n_obs, n_reg }` | `{ beta: [f64], residuals: [f64], r_squared }` |
| `Econ.wls` | Pure | `{ x: [f64], y: [f64], weights: [f64], n_obs, n_reg }` | `{ beta: [f64], r_squared }` |
| `Econ.iv_2sls` | Pure | `{ x_endogenous: [f64], z_instruments: [f64], y: [f64], n_obs, n_reg, n_instr }` | `{ beta: [f64], r_squared }` |
| `Econ.logistic_mle` | Pure | `{ x: [f64], y: [f64], n_obs, n_reg, max_iter, tolerance }` | `{ beta: [f64] }` |
| `Econ.eigenvector_centrality` | Pure | `{ adjacency: [f64], n, max_iter, tolerance }` | `{ centrality: [f64] }` |
| `Econ.degree_centrality` | Pure | `{ adjacency: [f64], n }` | `{ centrality: [f64] }` |
| `Econ.interbank_clearing` | Pure | `{ exposures: [f64], capital: [f64], n, max_rounds, tolerance }` | `{ clearing_payments: [f64] }` |
| `Econ.leontief_inverse` | Pure | `{ matrix: [f64], n, max_rounds, tolerance }` | `{ inverse: [f64] }` |
| `Econ.output_multipliers` | Pure | `{ leontief_inverse: [f64], n }` | `{ multipliers: [f64] }` |
| `Econ.validate_scalar_constraint` | Pure | `{ value, min, max }` | `{ valid }` |
| `Econ.aggregate_wealth` | Pure | — | `{ status }` (requires Agent structs) |
| `Econ.agent_based_aggregate_wealth` | Pure | — | `{ status }` (requires Agent structs) |
| `Econ.aggregate_paper_fills` | Pure | — | `{ status }` (requires Fill structs) |

### 11.3 Multi-agent orchestration bindings

Post-0.1 extensions exposing the agent runtime orchestration layer via `capability.invoke` IDs in the `Orchestration.*` namespace.

| Binding | Effect | Input | Output |
|---|---|---|---|
| `Orchestration.session_create` | External | `{ id: string, task: string }` | `{ id, task, status }` |
| `Orchestration.session_plan` | External | `{ id: string }` | `{ id, step_count, status }` |
| `Orchestration.session_execute` | External | `{ id: string }` | `{ id, status, node_count, results: [{node_id, node_name, success, agent_id}] }` |
| `Orchestration.session_status` | External | `{ id: string }` | `Record` (summary fields) |
| `Orchestration.roster_register` | External | `{ session_id, agent_id, did, name, role?, capabilities?: [string] }` | `{ session_id, agent_id, registered }` |
| `Orchestration.roster_list` | External | `{ session_id: string }` | `{ session_id, agents: [Record], count }` |
| `Orchestration.roster_capabilities` | External | `{ session_id: string }` | `{ session_id, capabilities: [string], count }` |

### 11.4 Asset persistence bindings

Post-0.1 extensions exposing the persistent asset store via `capability.invoke` IDs in the `Asset.persist_*` namespace. These complement the existing transient `Asset.create`/`add_temporal`/`add_topic`/`set_spatial` bindings.

| Binding | Effect | Input | Output |
|---|---|---|---|
| `Asset.persist` | External | `{ asset_id: string, kind: string, owner_did?: string }` | `{ asset_id, persisted }` |
| `Asset.persist_create` | External | `{ asset_id: string, kind: string, owner_did?: string }` | `{ asset_id, kind, persisted }` |
| `Asset.persist_add_temporal` | External | `{ asset_id, kind_iri, seconds, nanos?, duration_secs?, asserted_by?, confidence? }` | `{ asset_id, added }` |
| `Asset.persist_add_topic` | External | `{ asset_id: string, topic: string }` | `{ asset_id, topic, added }` |
| `Asset.persist_set_spatial` | External | `{ asset_id, anchor_iri, latitude?, longitude?, altitude? }` | `{ asset_id, anchor_iri, set }` |
| `Asset.persist_compile` | External | `{ asset_id: string }` | `{ asset_id, quin_count }` |
| `Asset.persist_temporal_span` | External | `{ asset_id: string }` | `{ asset_id, span_seconds }` |
| `Asset.persist_query_aspects` | External | `{ asset_id: string, kind_iri: string }` | `{ asset_id, kind_iri, aspects: [Record], count }` |
| `Asset.resolve` | Pure | `{ asset_id: string }` | `Record` (asset or null) |
| `Asset.resolve_by_spatial` | Pure | `{ anchor_iri: string }` | `{ assets: [Record], count }` |
| `Asset.resolve_by_topic` | Pure | `{ topic: string }` | `{ assets: [Record], count }` |
| `Asset.resolve_by_temporal` | Pure | `{ kind_iri: string }` | `{ assets: [Record], count }` |
| `Asset.list` | Pure | `{}` | `{ asset_ids: [string], count }` |
| `Asset.count` | Pure | `{}` | `{ count }` |

### 11.5 Linear algebra (app / REPL)

Post-0.1 Host family for dense linear algebra in Vibe apps and the Poet REPL. The dialect is current and may grow; ids live in paired catalogs (`vibe::catalog::ALL_INVOKE_IDS` and `poet_host::invoke::ids::ALL_BOUND`). Matrices are row-major `{ rows, cols, data }` records. `LinearAlgebra.gemm` is the BLAS-3 entry and MUST call the engine solver (`solvers::linear_algebra::gemm`), including the solver’s CPU floor and optional GPU offload when the machine actually has an accelerator.

| Binding | Effect | Input | Output |
|---|---|---|---|
| `LinearAlgebra.gemm` | Pure | `{ a, b, c?, alpha?, beta?, transa?, transb? }` | `{ c: { rows, cols, data } }` |
| `LinearAlgebra.matmul` | Pure | `{ a, b }` (lists or matrices) | list / matrix |
| `LinearAlgebra.dot` | Pure | `{ a, b }` number lists | `{ value }` |
| `LinearAlgebra.norm` | Pure | `{ a }` number list | `{ value }` (L2) |
| `LinearAlgebra.trace` | Pure | `{ a: { rows, cols, data } }` square | `{ value }` |
| `LinearAlgebra.identity` | Pure | `{ n }` (`1..=256`) | `{ a: { rows, cols, data } }` |
| `LinearAlgebra.inverse` | Pure | `{ a: { rows, cols, data } }` square | `{ a: { rows, cols, data } }` (fail if singular) |
| `LinearAlgebra.transpose` `determinant` `solve` | Pure | matrix records | family-specific |
| `LinearAlgebra.lu_*` `qr_*` `cholesky_*` `svd` `eigen_*` | Pure | matrix records | family-specific |

Hosts MUST fail closed on a dimension mismatch. WASM-ontology without `wasm-scientific` MUST return the scientific-profile diagnostic (E300) rather than a fake product.

### 11.6 Track B Puppeteer ABI, `STAGE-6:ACTUATE` & `N001–N007` Diagnostics (Implemented)

Implemented in `crates/vibe/src/puppeteer/` and `crates/vibe/src/animation/`:

1. **Frozen `#[repr(C, align(16))]` GPU Parcels (`crates/vibe/src/puppeteer/abi.rs`):**
   - `direction` (`aura` = `0` continuous state modulation | `pulse` = `1` discrete excitation) lowers to **`InstructiveDirectionEnvelope`** (**64 bytes**, `origin_and_radius`, `wind_vector_and_gust`, `time_bounds_and_phase`, `cohort_mask_and_flags`; `ALL_COHORTS_MASK = 0xFFFF_FFFF`).
   - `cohort` lowers to **`CohortDescriptor`** (**32 bytes**, `instance_offset`, `instance_count`, `diameter_min_m`, `diameter_max_m`, `matter_id`, `flexural_rigidity_ei`, `structural_damping`, `flags`: `WIND_COUPLED = 1<<0`, `ACOUSTIC_EMITTER = 1<<1`, `THERMAL_ACTIVE = 1<<2`).
   - `wind_field` lowers to **`FluidPressureField`** (**48 bytes**, `cell_origin`, `cell_dimensions`, `grid_resolution`).
   - Byte layouts match `Etalon` WGSL `std430` buffers byte-for-byte (`WCTS-0044`).
2. **`STAGE-6:ACTUATE` vs. Decoupled `legacy_compat` (`crates/vibe/src/animation/`):**
   - `DEFAULT_STAGE6_ACTUATE_PRESET` is **`cohort_envelope_actuate`** (`animation/families/timeline.rs`), driving correlated aero-structural, thermal, evaporative, particulate, optical, and `.qac` acoustic responses across cohorts on Etalon GPU compute.
   - Traditional spline/vertex **`keyframe_blend`** is decoupled into `animation::legacy_compat` and excluded from default `list_all_presets()`, retained strictly for read-only historical compatibility.
3. **Automated Nomenclature Diagnostics (`N001–N007`, `crates/vibe/src/puppeteer/nomenclature.rs`):**
   - `scan_nomenclature` inspects UTF-8 `.vibe` source (comments, strings, identifiers) and flags:
     - `N001`: `"3d asset"` → `Characterized Form (STEM-E) or Engineered Twin`
     - `N002`: `"3d scene"` → `Characterized Place (STEP)`
     - `N003`: `"living form"` → `Characterized Form (STEM-E)`
     - `N004`: `"living world"` → `Characterized Place (STEP)`
     - `N005`: `"trueform"` → `Characterized Form (STEM-E)`
     - `N006` / `N007`: prohibited identity vocabulary (`WCTS-0001` §2.2) → `fiduciary / guardianship / human-agency`

---

## 12. Normative examples (MUST parse and type-check)

### 12.1 Pure cell (HCF host only)

```vibe
= math.max(0, math.min(100, score))
```

### 12.2 Module: query and alert

```vibe
module <https://qualiadb.org/modules/clinic_alerts>;
prefix clinic: <https://qualiadb.org/clinic/>;
prefix snomed: <http://snomed.info/id/>;

requires [
    capability("graph.read", context: clinic:telemetry),
    capability("graph.write", context: clinic:alerts),
    capability("aura.validate"),
    capability("pulse.publish", topic: "clinic/alerts")
];

effect fn raise_alert(sensor: Iri, value: f64) budget(steps: 20000) -> Result<Receipt, string> {
    if value <= 85.0 {
        return Ok(receipt_empty());
    }

    let proposition = <<( sensor clinic:emitsAlert clinic:Overheat )>>;
    let stated = << sensor clinic:emitsAlert clinic:Overheat ~ clinic:claim_1 >>;

    transaction {
        graph.stage(stated);
        aura.validate(clinic:claim_1, clinic:EmergencyAlertShape)?;
        graph.commit()?;
    };

    effect pulse.publish("clinic/alerts", { sensor: sensor, value: value })?;
    return Ok(receipt_empty());
}

on pulse:message(topic: string, value: f64) budget(steps: 20000) -> Result<Receipt, string> {
    return raise_alert(clinic:sensor_1, value);
}
```

`receipt_empty` is a host Pure helper returning an empty `Receipt`. Implementations MAY name it `receipt.none`.

### 12.3 Bounded query

```vibe
pure fn count_conditions(kind: Iri) -> Result<i64, string> {
    let rows = graph.query(?s, clinic:hasCondition, kind, take: 64)?;
    let mut n: i64 = 0;
    for row in rows {
        n = n + 1;
    }
    return Ok(n);
}
```

---

## 13. Negative fixtures (MUST reject)

| Id | Source fragment | Why |
|---|---|---|
| N1 | `a<b` | relational `<` without spaces |
| N2 | `<< id \| s p o >>` | not RDF 1.2 |
| N3 | `<<[ s p o g prov ]>>` | raw Quin literal forbidden |
| N4 | cell `= pulse.publish("t", 1)` | External in Pure cell |
| N5 | `while true { }` | unbounded loop |
| N6 | module that calls `graph.commit` without `capability("graph.write")` | authority |
| N7 | `on tick() { graph.query(?s, ?p, ?o, take: 1); }` | hot path must not query |

---

## 14. Implementation placement

| Piece | Crate | Reason |
|---|---|---|
| Lexer, parser, AST, type/effect check, AST interpreter, Puppeteer ABI | workspace crate `vibe` | Must not grow `qualia-core-db` monolith |
| `#![no_std]` embedding ABI & provider descriptors | `vibescript-abi` (`WCTS-0051`) | Zero-copy cross-host contract |
| Quin seal, graph snapshot, SHACL, telemetry | `qualia-core-db` / `qualia-client-core` | Existing truth |
| Native GUI host (load `.qap`/`.vibe`, grant caps, dispatch `on`) | **Aether** (`packages/native`) + `webizen-os-shell` / Poet | Native GPU production host (`WCTS-0052`) |
| WASM | `vibe` with `wasm32-unknown-unknown` | Same interpreter |

Parser implementation: custom (e.g. `logos` + recursive descent or `chumsky`). **Do not** embed Rhai as the Vibe surface — RDF literals, `requires`, and effect checking would become a second language (Gemini’s Rhai path is recorded as a rejected 0.1 option).

Extensions later: WASM Component Model for sandboxed codecs; **child processes** (not Start-menu apps) for GPU/HSM, registered into the capability table (consult PDF). 0.1 does not load extensions.

---

## 15. Conformance bar for “0.1 implemented”

1. Every §12 example parses, type-checks, and evaluates on `native-desktop` and `wasm32`.
2. Every §13 fixture is rejected with a stable diagnostic code.
3. No public API writes Quin `parity` or metadata overlays.
4. Pure cells cannot reach Pulse, graph write, or time.
5. `graph.query` without `take` is a type/effect error.
6. Tests live in `vibe` and do not require a GPU.

Until those six hold, documents MUST say **0.1-draft**, not v1.0.

---

## 16. Out of 0.1 (explicit)

Capturing closures (non-capturing `|x| expr` **is** in 0.1); generics beyond `Option`/`Result`/`List`; interpolation; package signatures; SHACL-AF / ShEx as complete engines; Bao HMC v2; “mathematically perfect” speech; `no_std` edge; enumerating Qualia’s full capability matrix as keywords. Optional stack bytecode (`vibe-bc-0.1`) does not compile lambda/tween/graph/modal — the AST interpreter is the 0.1 authoring runtime.

---

## 17. Declarative UI Presentation, Native Aether/Etalon Zero-CSS GPU UI & Zero-Recompilation Workflow

VibeScript serves as the authoring language for dynamic UI surfaces across **Aether** native hosts and the Poet Workbench (`WCTS-0052`, `WCTS-0054`). By evaluating declarative presentation blocks (`present`, structured `VibeUiNode` trees, and reactive cells), the host updates and hot-reloads interfaces in real time without recompiling the Rust/WASM binary.

### 17.1 Two Rendering Backends (One Semantic Tree)

1. **Canonical Production Target — Native Aether / Etalon Zero-CSS GPU UI (`WCTS-0052`):** `VibeUiNode` trees lower directly into Aether native RSX / `refract` lens primitives rendered on **Etalon** GPU (`packages/native`, zero CSS parser or JavaScript/V8 runtime required). Semantic appearance tokens map to observer-governed `webizen:InformaticsFiduciary` hospitality palettes rather than static CSS stylesheets.
2. **Legacy WebView / WASM HTML-DOM Compatibility:** Browser/WASM compatibility hosts MAY reconcile the identical `VibeUiNode` tree into custom elements (`<q-dock-panel>`, `<q-subtray>`) and CSS tokens; this compatibility path does not constitute native production readiness.

### 17.2 UI Node Model

UI structures are declared as structured VibeScript records or returned directly from evaluated scripts:

```vibe
let dock_ui = {
    type: "dock_panel",
    id: "aura_tray",
    title: "Aura Tray",
    badge: "4/4 Valid",
    collapsed: false,
    children: [
        {
            type: "subtray",
            title: "SHACL Shapes",
            badge: "4/4",
            collapsed: false,
            children: [
                { type: "shacl_shape", shape: "soc:PeerShape", conformant: true, nodes: 42 },
                { type: "shacl_shape", shape: "health:RecordShape", conformant: true, nodes: 15 }
            ]
        },
        {
            type: "subtray",
            title: "Ontologies & Schemas",
            badge: "5 Active",
            collapsed: false,
            children: [
                { type: "metric", label: "qdb:", value: "ns.civics.au", tone: "accent" },
                { type: "button", label: "Export Chronicle", action: "export_hmc" }
            ]
        }
    ]
};
return dock_ui;
```

### 17.3 Zero-Recompilation Loop

1. **Authoring:** Developers and agents modify `.vibe` source in files or through the embedded live editor (checked against `N001–N007` nomenclature diagnostics).
2. **Evaluation:** `vibe::Engine` parses and evaluates the AST into a `VibeUiNode` tree with gas limits and memory bounds (using `vibescript-abi` host contracts, `WCTS-0051`).
3. **Reconciliation:** The **Aether** native RSX / Etalon GPU compositor (or legacy WebView compatibility reconciler) updates panels, trays, and interactive lenses in place without a Rust/Cargo rebuild.

