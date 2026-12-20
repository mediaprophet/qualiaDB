# Q42 Symbolic Algebra Encoding & Numeric Algebra Surface

- **Spec ID:** `WCTS-0024`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Candidate Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** Symbolic CAS (`specialized_libs/symbolic_algebra.rs`) with full 14-kind `Expr` tree including `Exp`, `Ln`, `Sin`, `Cos`, `Tan`, post-order 48-byte `NQuin` encoding with 5-field XOR parity (`to_quins` / `from_quins`), numeric algebra (`specialized_libs/linear_algebra.rs`), MCP `cas` / `algebra_*` tools, SHACL shapes (`shapes/specialized-libraries.shacl.ttl`), Groth16 fixed-point `private_matrix_multiply`, and transparent post-quantum ZK backend (`crypto::zk_pq`, `WCTS-0030`).
  - **Proposed:** Overflow `Q42LEX` indirection for variable names longer than 8 bytes; migrating legacy `https://webizen.org/q42#` shape IRIs in `shapes/specialized-libraries.shacl.ttl` onto `https://ns.civics.au/qualiadb/core#` via `v19-bridge.n3`.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qdb:`, `qfmt:`, `qrel:`, bridged to legacy `https://webizen.org/q42#` via RDFS/`skos:closeMatch`)
- **Companion Specifications:** [`q42-format-internal-draft.md`](q42-format-internal-draft.md) (`WCTS-0012`), [`q42-10d-tensor-standard.md`](q42-10d-tensor-standard.md) (`WCTS-0015`), [`pqc-cryptographic-suite-standard.md`](pqc-cryptographic-suite-standard.md) (`WCTS-0030`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## Abstract

This standard defines (a) a textual grammar for symbolic algebraic expressions, (b) a canonical, lossless post-order encoding of those expressions into 48-byte `NQuin` frames so symbolic results can be stored in `.q42` volumes and cited with provenance, and (c) the interoperable MCP tool and SHACL surface for symbolic (CAS) and numeric algebra primitives.

Reference implementation (`qualiaDB@0.0.41.6`): `crates/qualia-core-db/src/specialized_libs/symbolic_algebra.rs` (CAS) and `crates/qualia-core-db/src/specialized_libs/linear_algebra.rs` (numeric). The CAS layer is distinct from `solvers/symbolic_logic` (SAT / defeasible logic).

---

## 1. Expression Model (`Expr`)

A symbolic expression `Expr` is a finite tree over the following 14 node kinds:

| Kind | Arity | Meaning |
|---|---|---|
| `Const(f64)` | 0 | Real literal |
| `Var(name)` | 0 | Free variable, identified by a UTF-8 name |
| `Add(a, b)` | 2 | `a + b` |
| `Sub(a, b)` | 2 | `a − b` |
| `Mul(a, b)` | 2 | `a · b` |
| `Div(a, b)` | 2 | `a / b` |
| `Pow(a, e: i32)` | 1 | `a` raised to an integer exponent `e` |
| `Neg(a)` | 1 | `−a` |
| `Sqrt(a)` | 1 | Principal square root `√a` |
| `Exp(a)` | 1 | Natural exponential $e^a$ |
| `Ln(a)` | 1 | Natural logarithm $\ln(a)$ |
| `Sin(a)` | 1 | Sine $\sin(a)$ (radians) |
| `Cos(a)` | 1 | Cosine $\cos(a)$ (radians) |
| `Tan(a)` | 1 | Tangent $\tan(a)$ (radians) |

Two expressions are structurally equal iff their trees are identical.

---

## 2. Textual Grammar (NORMATIVE)

```text
expr   = term (('+' | '-') term)*
term   = factor (('*' | '/') factor)*
factor = unary ('^' ['-'] integer)?       // exponent is an integer literal
unary  = '-' unary | base
base   = number | ident | unop '(' expr ')' | '(' expr ')'
unop   = 'sqrt' | 'exp' | 'ln' | 'sin' | 'cos' | 'tan'
number = digits ['.' digits]
ident  = (alpha | '_') (alphanumeric | '_')*
```

`*`/`/` bind tighter than `+`/`-`; `^` binds tighter than unary minus on the base. Unary operator keywords (`sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`) are reserved identifiers. Malformed input **MUST** return an error (never panic).

---

## 3. `NQuin` Tree Encoding (NORMATIVE)

An expression serializes to a `Vec<NQuin>` in **post-order**: every node appears AFTER its children, so **the root is the LAST element**. Each node occupies one 48-byte `NQuin` and references children by zero-based sequence index (`subject` carries the node's own index for readability):

| Kind | `predicate` (`q_hash(tag)`) | `object` | `context` | `metadata` |
|---|---|---|---|---|
| `Const` | `cas:const` | `f64::to_bits` | 0 | 0 |
| `Var` | `cas:var` | Packed UTF-8 name (§3.1) | 0 | Name byte length |
| `Add` | `cas:add` | Left child index | Right child index | 0 |
| `Sub` | `cas:sub` | Left index | Right index | 0 |
| `Mul` | `cas:mul` | Left index | Right index | 0 |
| `Div` | `cas:div` | Left index | Right index | 0 |
| `Pow` | `cas:pow` | Base child index | 0 | Exponent (`i32` as `u64`) |
| `Neg` | `cas:neg` | Child index | 0 | 0 |
| `Sqrt` | `cas:sqrt` | Child index | 0 | 0 |
| `Exp` | `cas:exp` | Child index | 0 | 0 |
| `Ln` | `cas:ln` | Child index | 0 | 0 |
| `Sin` | `cas:sin` | Child index | 0 | 0 |
| `Cos` | `cas:cos` | Child index | 0 | 0 |
| `Tan` | `cas:tan` | Child index | 0 | 0 |

`parity` **MUST** be the canonical 5-field fold `subject ^ predicate ^ object ^ context ^ metadata` (`NQuin::calculate_parity`). Unified `.q42` v3/v4 volume verification MUST reject 4-field folds.

### 3.1 Variable-Name Packing & Round-Trip Guarantee
Short variable names pack little-endian into `object` (up to `8` bytes; `metadata` stores exact byte length; names longer than 8 bytes truncate with a warning pending future `Q42LEX` overflow support). For all expressions with variable names $\le 8$ bytes, `from_quins(to_quins(e)) == e`, every emitted `NQuin` satisfies `verify_ecc_parity()`, and out-of-range child indices or unknown predicate tags fail closed.

---

## 4. Operations Surface & SHACL Configuration Shapes

### 4.1 Symbolic (CAS) — MCP Tool `cas`
`op ∈ { differentiate, simplify, expand, evaluate, solve_quadratic, factor }`:
- `differentiate(expr, var)` → symbolic derivative (sum, product, quotient, power, chain, `sqrt`, `exp`, `ln`, `sin`, `cos`, `tan` rules)
- `simplify(expr)` → bounded fixpoint constant folding and identity elimination
- `expand(expr)` → distributes products and small ($\le 8$) integer powers over sums
- `evaluate(expr, env)` → numeric evaluation under `{var → f64}`
- `solve_quadratic(a, b, c)` → two root expressions
- `factor(a, b, c, var)` → real quadratic factorization `a·(x−r₁)(x−r₂)` or `null`

### 4.2 Numeric Algebra — MCP Tools
- `algebra_solve_polynomial` — descending `coeffs` → all real + complex `{re, im}` roots (closed-form quadratic; Durand–Kerner for general degree).
- `algebra_matrix_analyze` — `op ∈ { determinant, eigenvalues, eigen_symmetric, svd }` over row-major `rows × cols` `f64` arrays (LU partial pivoting, cyclic Jacobi, Faddeev–LeVerrier, `AᵀA` SVD).

### 4.3 SHACL Shapes & Namespace Migration
Canonical validation shapes live under `https://ns.civics.au/qualiadb/core#` (`qdb:PolynomialSolveShape`, `qdb:SingularValueDecompositionShape`, `qdb:DeterminantShape`, `qdb:SymbolicExpressionShape` covering all 14 operators including `exp`, `ln`, `sin`, `cos`, `tan`, and `qdb:SymbolicOperationShape`), bridged via `core-ontologies/v19-bridge.n3` to legacy `https://webizen.org/q42#` IRIs in `shapes/specialized-libraries.shacl.ttl` and `specialized_libs_shacl.rs`.

---

## 5. Numeric Precision & Zero-Knowledge Backends (Groth16 & Transparent PQ ZK `crypto::zk_pq`)

- Numeric algebra operates in IEEE 754 `f64` with documented iterative tolerances.
- **Groth16 Fixed-Point Matrix Proof (`private_matrix_multiply`):** Proves `A·B = C` over fixed-point scale `1e6` (`Σ a'·b' = C'`, decoded as `C'/S²`, exact for integer matrices).
- **Post-Quantum Transparent ZK (`crates/qualia-core-db/src/crypto/zk_pq/`, `WCTS-0030`):** Because pairing-based Groth16 is not quantum-resistant for long-lived evidentiary proofs, post-quantum verifiable algebraic and range/culling proofs target the backend-agnostic ZK trait and transparent FRI/STARK post-quantum backend in `crypto::zk_pq` (shared with `crypto::zk_culling` and `crypto::zk_predicates`), eliminating trusted setups and pairing assumptions.

---

## 6. Provenance, Citation & Conformance Vectors

`expr_citation_hash(e)` = `q_hash` of the canonical `Display` form of `e`. Conforming implementations MUST pass:
- `differentiate("x^3 - 2*x^2 + 5", x)` at `x = 2` → `4`
- `x² − 5x + 6` → `{2, 3}`; `x² + 1` → `{±i}`; `x⁴ − 1` → `{1, −1, i, −i}`
- `[[2, 1], [1, 2]]` eigenvalues `{1, 3}`, SVD reconstruction `‖A − UΣVᵀ‖ < 1e-9`
- `from_quins(to_quins(parse("sin(x) + exp(2*x)")))` lossless round-trip with valid 5-field parity
- Reference tests: `specialized_libs::symbolic_algebra::tests`, `specialized_libs::linear_algebra::tests` (`qualiaDB@0.0.41.6`).
