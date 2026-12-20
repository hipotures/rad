# Minimum conversion costs for the two tensor witnesses

On 2026-12-20 both signed representatives attained the same minimum
conversion score at fixed forward leg budgets (11, 13, 13). The score
is the sum of row weights minus nine per basis, as in
[Sidebottom v1, Section 4](https://arxiv.org/html/2611.12907v1#S4).
The one-shot cost includes all input and output conversions.

| Rust orbit | Signed targets per basis A/B/C | Conversion A/B/C | Core | One-shot before → after | Server time |
|---|---|---|---:|---|---:|
| [4](Ring51Converted0004.lean) | 9/8/9 | 5/4/3 | 51 | 82 → 63 | 0.311 s |
| [16](Ring51Converted0016.lean) | 9/8/9 | 5/4/3 | 51 | 86 → 63 | 0.306 s |

The B basis includes one additional unit vector. All six determinants are
+1. Both [orbit 4](Ring51Converted0004.py) and [orbit 16](Ring51Converted0016.py)
programs use 23 ordered products, 63 binary additions or subtractions and
zero unary negations. The forward C chain transposes to 27 additions.
Orbit 16 represents the diagonal orbit of historical model 12. The
previous B timeout left its score open.

The minimum applies to these representatives and the specified score,
with 7 to 9 target forms and the remaining basis slots filled by unit
vectors. This does not optimize other representatives, shared conversion
subexpressions, arbitrary free forms, or the flat circuit model. The
paper's class-wide flat lower bound of 58 leaves a gap of five to 63.

## Search and independent lower bound

The [Rust implementation](../../code/ring51/conversion.rs) supplements
the distinct targets with zero to two extra unit rows, requiring these
rows in the basis. A unit already among targets counts as a target.
It enumerates possible additional helper forms as signed pair sums of
targets, units and earlier helpers, up to the remaining budget. The
rank bound from the [previous audit](../20261220T1624Z-tensor/report.md)
prunes impossible sets. Closure over all triples checks reachability
before replay. A basis must be unimodular.

The [independent Python check](../../code/audit_conversions.py) enumerates
all strictly cheaper bases without using the Rust rank bound. With d
distinct targets, k of them free and budget a, at most a − (d − k)
operations remain for helpers. The counts below apply separately to
each orbit.

| Leg | d | a | Strictly cheaper candidates | Unimodular | Reach all targets |
|---|---:|---:|---:|---:|---:|
| A | 20 | 11 | 64 | 0 | 0 |
| B | 20 | 13 | 840 | 35 | 0 |
| C | 21 | 13 | 63 | 5 | 0 |

All cheaper unimodular B and C choices have zero helper budget. In
particular, B has only four unit targets. A price below four therefore
requires seven target rows and two additional units. C has six unit
targets, so a price below three requires eight target rows and one
additional unit. Repeatedly adding every reachable target up to sign
is complete in this case since adding a target never prevents another
operation. None of the cheaper choices reaches the whole leg.

Lean 4.37.1 and 4.36.0 with matching Mathlib versions checked both
matrix identities over arbitrary rings. Both declarations report
only `[propext, Classical.choice, Quot.sound]`. The operation counts,
signs and minimum are checked computationally outside Lean.

## Reproduction

The inputs are the [archived original sweep](../../evidence/20261220T1624Z-tensor/)
and the [fixed support](../../fixtures/i12w219c23fg.bits). The
[result archive](../../evidence/20261220T1634Z-conversions/) includes
both full JSON witnesses and a digest manifest. The server used the
Rust 1.100.1 release build with native CPU flags and 16 Rayon threads.
The times above are single wall-clock observations excluding compilation.
The B searches took 0.299 s and 0.294 s respectively. A two-thread local
replay reproduced both output files byte for byte.

From the topic directory use Bash and a fresh output directory.

```bash
set -e
export CARGO_TARGET_DIR="$PWD/work/target"
export RUSTFLAGS="-C target-cpu=native"
export RAYON_NUM_THREADS=16
cargo build --manifest-path code/ring51/Cargo.toml --release --locked
bin="$CARGO_TARGET_DIR/release/ring51"
d=$(mktemp -d work/conversions.XXXXXX)
for id in 0004 0016; do
    f=orbit-$id.json
    gzip -dc evidence/20261220T1624Z-tensor/$f.gz > "$d/input-$f"
    "$bin" minimize fixtures/i12w219c23fg.bits "$d/input-$f" "$d/$f"
    "$bin" verify fixtures/i12w219c23fg.bits "$d/$f"
    gzip -dc evidence/20261220T1634Z-conversions/$f.gz | cmp - "$d/$f"
done
python3 code/audit_conversions.py fixtures/i12w219c23fg.bits \
    evidence/20261220T1624Z-tensor evidence/20261220T1634Z-conversions
bash code/check_tensor.sh 4.37.1
bash code/check_tensor.sh 4.36.0
```

The last two commands require elan and initial network access as in
the [tensor environment instructions](../20261220T1624Z-tensor/report.md).
They regenerate and compare the retained programs before invoking Lean.
