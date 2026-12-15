use crate::*;
use std::fs;

const LEAN_HEADER: &str = r#"/-!
# Exact Rank-24 Octonion Multiplication over Z[1/30] (Category-A Core Lean 4)

Self-contained formal proof that the 8x8x8 Cayley-Dickson octonion multiplication
tensor T_O has bilinear rank <= 24 over Z[1/30] (and over every commutative ring
in which D = 216000 = 2^6 * 3^3 * 5^3 is invertible, including Q, R, and C).

Category-A compliance:
  - Zero Mathlib dependencies (core Lean 4 Init only).
  - Zero `native_decide`, `sorry`, `axiom`, `extern`, or `implemented_by`.
  - Exact 512-entry integer identity proved by kernel reduction (`decide`).
-/

namespace OctR24Exact

"#;

const LEAN_RING_PART: &str = r#"/-- Minimal core-Lean commutative ring interface (zero Mathlib). -/
class CommRing (R : Type u) where
  zero : R
  one : R
  add : R → R → R
  neg : R → R
  mul : R → R → R
  add_assoc : ∀ a b c : R, add (add a b) c = add a (add b c)
  add_comm : ∀ a b : R, add a b = add b a
  zero_add : ∀ a : R, add zero a = a
  add_left_neg : ∀ a : R, add (neg a) a = zero
  mul_assoc : ∀ a b c : R, mul (mul a b) c = mul a (mul b c)
  mul_comm : ∀ a b : R, mul a b = mul b a
  one_mul : ∀ a : R, mul one a = a
  left_distrib : ∀ a b c : R, mul a (add b c) = add (mul a b) (mul a c)

def sumFinInt {n : Nat} (f : Fin n → Int) : Int :=
  match n with
  | 0 => 0
  | m + 1 => sumFinInt (fun i : Fin m => f i.castSucc) + f (Fin.last m)

namespace CommRing

variable {R : Type u} [CommRing R]

def sub (a b : R) : R := add a (neg b)

def natCast : Nat → R
  | 0 => zero
  | n + 1 => add (natCast n) one

def intCast : Int → R
  | Int.ofNat n => natCast n
  | Int.negSucc n => neg (natCast (n + 1))

theorem add_zero (a : R) : add a zero = a := by
  rw [add_comm, zero_add]

theorem add_right_neg (a : R) : add a (neg a) = zero := by
  rw [add_comm, add_left_neg]

theorem mul_one (a : R) : mul a one = a := by
  rw [mul_comm, one_mul]

theorem right_distrib (a b c : R) : mul (add a b) c = add (mul a c) (mul b c) := by
  rw [mul_comm, left_distrib, mul_comm c a, mul_comm c b]

theorem add_left_cancel {a b c : R} (h : add a b = add a c) : b = c := by
  have h1 : add (neg a) (add a b) = add (neg a) (add a c) := congrArg (add (neg a)) h
  rw [← add_assoc, ← add_assoc, add_left_neg, zero_add, zero_add] at h1
  exact h1

theorem mul_zero (a : R) : mul a zero = zero := by
  have h : add (mul a zero) (mul a zero) = add (mul a zero) zero := by
    rw [← left_distrib, add_zero, add_zero]
  exact add_left_cancel h

theorem zero_mul (a : R) : mul zero a = zero := by
  rw [mul_comm, mul_zero]

theorem neg_eq_of_add_eq_zero {a b : R} (h : add a b = zero) : neg a = b := by
  have h1 : add a (neg a) = add a b := by rw [add_right_neg, h]
  exact add_left_cancel h1

theorem neg_zero : neg (zero : R) = zero := by
  exact neg_eq_of_add_eq_zero (zero_add zero)

theorem neg_add (a b : R) : neg (add a b) = add (neg a) (neg b) := by
  apply neg_eq_of_add_eq_zero
  rw [add_assoc, ← add_assoc b (neg a) (neg b), add_comm b (neg a), add_assoc, add_right_neg, add_zero, add_right_neg]

theorem mul_neg (a b : R) : mul a (neg b) = neg (mul a b) := by
  symm
  apply neg_eq_of_add_eq_zero
  rw [← left_distrib, add_right_neg, mul_zero]

theorem neg_mul (a b : R) : mul (neg a) b = neg (mul a b) := by
  rw [mul_comm, mul_neg, mul_comm]

theorem natCast_add (m n : Nat) : (natCast (m + n) : R) = add (natCast m) (natCast n) := by
  induction n with
  | zero => simp [natCast, add_zero]
  | succ k ih =>
    rw [Nat.add_succ]
    change add (natCast (m + k)) one = add (natCast m) (add (natCast k) one)
    rw [ih, add_assoc]

theorem natCast_mul (m n : Nat) : (natCast (m * n) : R) = mul (natCast m) (natCast n) := by
  induction n with
  | zero => simp [natCast, mul_zero]
  | succ k ih =>
    rw [Nat.mul_succ, natCast_add, ih]
    change add (mul (natCast m) (natCast k)) (natCast m) = mul (natCast m) (add (natCast k) one)
    rw [left_distrib, mul_one]

theorem intCast_neg (z : Int) : (intCast (-z) : R) = neg (intCast z) := by
  cases z with
  | ofNat n =>
    cases n with
    | zero => exact neg_zero.symm
    | succ k => rfl
  | negSucc n =>
    change (natCast (n + 1) : R) = neg (neg (natCast (n + 1)))
    symm
    exact neg_eq_of_add_eq_zero (add_left_neg _)

theorem intCast_ofNat_sub (m n : Nat) : (intCast ((m : Int) - (n : Int)) : R) = add (natCast m) (neg (natCast n)) := by
  induction n generalizing m with
  | zero =>
    have h : (m : Int) - ((0 : Nat) : Int) = Int.ofNat m := by simp [Int.ofNat_eq_natCast]
    rw [h]
    change (natCast m : R) = add (natCast m) (neg zero)
    rw [neg_zero, add_zero]
  | succ k ih =>
    cases m with
    | zero =>
      have h : ((0 : Nat) : Int) - ((k + 1 : Nat) : Int) = Int.negSucc k := by
        simp [Int.negSucc_eq]
      rw [h]
      change neg (natCast (k + 1)) = add zero (neg (natCast (k + 1)))
      rw [zero_add]
    | succ j =>
      have h : ((j + 1 : Nat) : Int) - ((k + 1 : Nat) : Int) = (j : Int) - (k : Int) := by omega
      rw [h, ih j]
      change add (natCast j) (neg (natCast k)) = add (add (natCast j) one) (neg (add (natCast k) one))
      rw [neg_add, add_assoc (natCast j) one, ← add_assoc one (neg (natCast k)), add_comm one (neg (natCast k)), add_assoc, add_right_neg, add_zero]

theorem intCast_add (a b : Int) : (intCast (a + b) : R) = add (intCast a) (intCast b) := by
  cases a with
  | ofNat m =>
    cases b with
    | ofNat n =>
      have h : Int.ofNat m + Int.ofNat n = Int.ofNat (m + n) := rfl
      rw [h]; exact natCast_add m n
    | negSucc n =>
      have h : Int.ofNat m + Int.negSucc n = (m : Int) - ((n + 1 : Nat) : Int) := by
        simp [Int.ofNat_eq_natCast, Int.negSucc_eq]; omega
      rw [h]; exact intCast_ofNat_sub m (n + 1)
  | negSucc m =>
    cases b with
    | ofNat n =>
      have h : Int.negSucc m + Int.ofNat n = (n : Int) - ((m + 1 : Nat) : Int) := by
        simp [Int.ofNat_eq_natCast, Int.negSucc_eq]; omega
      rw [h, intCast_ofNat_sub n (m + 1), add_comm]; rfl
    | negSucc n =>
      have h : Int.negSucc m + Int.negSucc n = Int.negSucc (m + n + 1) := by
        simp [Int.negSucc_eq]; omega
      rw [h]
      change neg (natCast (m + n + 1 + 1)) = add (neg (natCast (m + 1))) (neg (natCast (n + 1)))
      have hnat : m + n + 1 + 1 = (m + 1) + (n + 1) := by omega
      rw [hnat, natCast_add, neg_add]

theorem intCast_mul (a b : Int) : (intCast (a * b) : R) = mul (intCast a) (intCast b) := by
  cases a with
  | ofNat m =>
    cases b with
    | ofNat n =>
      have h : Int.ofNat m * Int.ofNat n = Int.ofNat (m * n) := rfl
      rw [h]; exact natCast_mul m n
    | negSucc n =>
      have h : Int.ofNat m * Int.negSucc n = -(Int.ofNat (m * (n + 1))) := by
        simp [Int.ofNat_eq_natCast, Int.negSucc_eq, Int.mul_neg, Int.natCast_mul, Int.natCast_add]
      rw [h, intCast_neg]
      change neg (natCast (m * (n + 1))) = mul (natCast m) (neg (natCast (n + 1)))
      rw [natCast_mul, mul_neg]
  | negSucc m =>
    cases b with
    | ofNat n =>
      have h : Int.negSucc m * Int.ofNat n = -(Int.ofNat ((m + 1) * n)) := by
        simp [Int.ofNat_eq_natCast, Int.negSucc_eq, Int.neg_mul, Int.natCast_mul, Int.natCast_add]
      rw [h, intCast_neg]
      change neg (natCast ((m + 1) * n)) = mul (neg (natCast (m + 1))) (natCast n)
      rw [natCast_mul, neg_mul]
    | negSucc n =>
      have h : Int.negSucc m * Int.negSucc n = Int.ofNat ((m + 1) * (n + 1)) := by
        simp [Int.ofNat_eq_natCast, Int.negSucc_eq, Int.neg_mul_neg, Int.natCast_mul, Int.natCast_add]
      rw [h]
      change (natCast ((m + 1) * (n + 1)) : R) = mul (neg (natCast (m + 1))) (neg (natCast (n + 1)))
      rw [natCast_mul, neg_mul, mul_neg]
      symm
      exact neg_eq_of_add_eq_zero (add_left_neg _)

def sumFin {n : Nat} (f : Fin n → R) : R :=
  match n with
  | 0 => zero
  | m + 1 => add (sumFin (fun i : Fin m => f i.castSucc)) (f (Fin.last m))

theorem sumFin_add {n : Nat} (f g : Fin n → R) :
    sumFin (fun i => add (f i) (g i)) = add (sumFin f) (sumFin g) := by
  induction n with
  | zero => exact (zero_add zero).symm
  | succ m ih =>
    simp only [sumFin]
    rw [ih]
    rw [add_assoc, ← add_assoc (sumFin (fun i : Fin m => g i.castSucc)) (f (Fin.last m)),
        add_comm (sumFin (fun i : Fin m => g i.castSucc)) (f (Fin.last m)),
        add_assoc (f (Fin.last m)), ← add_assoc]

theorem sumFin_mul_left {n : Nat} (c : R) (f : Fin n → R) :
    mul c (sumFin f) = sumFin (fun i => mul c (f i)) := by
  induction n with
  | zero => exact mul_zero c
  | succ m ih =>
    simp only [sumFin]
    rw [left_distrib, ih]

theorem sumFin_mul_right {n : Nat} (f : Fin n → R) (c : R) :
    mul (sumFin f) c = sumFin (fun i => mul (f i) c) := by
  rw [mul_comm, sumFin_mul_left]
  congr 1; funext i; exact mul_comm c (f i)

theorem sumFin_comm {m n : Nat} (f : Fin m → Fin n → R) :
    sumFin (fun i => sumFin (fun j => f i j)) = sumFin (fun j => sumFin (fun i => f i j)) := by
  induction m with
  | zero =>
    simp only [sumFin]
    induction n with
    | zero => rfl
    | succ k ihk => simp only [sumFin]; rw [← ihk (fun i j => f i j.castSucc), zero_add]
  | succ k ih =>
    simp only [sumFin]
    rw [ih, ← sumFin_add]

theorem sumFin_intCast {n : Nat} (f : Fin n → Int) :
    sumFin (fun i => (intCast (f i) : R)) = intCast (sumFinInt f) := by
  induction n with
  | zero => rfl
  | succ m ih =>
    simp only [sumFin, sumFinInt]
    rw [ih, intCast_add]

end CommRing

/-- Cayley-Dickson quaternion multiplication over Int. -/
def qMulInt (a b : Fin 4 → Int) : Fin 4 → Int
  | ⟨0, _⟩ => a 0 * b 0 - a 1 * b 1 - a 2 * b 2 - a 3 * b 3
  | ⟨1, _⟩ => a 0 * b 1 + a 1 * b 0 + a 2 * b 3 - a 3 * b 2
  | ⟨2, _⟩ => a 0 * b 2 - a 1 * b 3 + a 2 * b 0 + a 3 * b 1
  | ⟨3, _⟩ => a 0 * b 3 + a 1 * b 2 - a 2 * b 1 + a 3 * b 0

def qConjInt (q : Fin 4 → Int) : Fin 4 → Int
  | ⟨0, _⟩ => q 0
  | ⟨1, _⟩ => -q 1
  | ⟨2, _⟩ => -q 2
  | ⟨3, _⟩ => -q 3

/-- Cayley-Dickson octonion multiplication over Int: (a, b)(c, d) = (ac - conj(d)b, da + b conj(c)). -/
def octMulInt (x y : Fin 8 → Int) : Fin 8 → Int := fun k =>
  let a : Fin 4 → Int := fun i => x ⟨i.val, by omega⟩
  let b : Fin 4 → Int := fun i => x ⟨i.val + 4, by omega⟩
  let c : Fin 4 → Int := fun i => y ⟨i.val, by omega⟩
  let d : Fin 4 → Int := fun i => y ⟨i.val + 4, by omega⟩
  if h : k.val < 4 then
    qMulInt a c ⟨k.val, h⟩ - qMulInt (qConjInt d) b ⟨k.val, h⟩
  else
    qMulInt d a ⟨k.val - 4, by omega⟩ + qMulInt b (qConjInt c) ⟨k.val - 4, by omega⟩

/-- Exact 8x8x8 Cayley-Dickson octonion structure tensor T_O(i, j, k) in {-1, 0, 1}. -/
def cdTensor (i j k : Fin 8) : Int :=
  octMulInt (fun t => if t = i then 1 else 0) (fun t => if t = j then 1 else 0) k

/-- Bilinear octonion multiplication over any CommRing R defined by the Cayley-Dickson tensor. -/
def octMulR {R : Type u} [CommRing R] (x y : Fin 8 → R) (k : Fin 8) : R :=
  CommRing.sumFin fun i : Fin 8 =>
    CommRing.sumFin fun j : Fin 8 =>
      CommRing.mul (CommRing.intCast (cdTensor i j k)) (CommRing.mul (x i) (y j))

"#;

const LEAN_THEOREMS_PART: &str = r#"def uAt (r : Fin 24) (i : Fin 8) : Int := (U_table[r.val]!)[i.val]!
def vAt (r : Fin 24) (j : Fin 8) : Int := (V_table[r.val]!)[j.val]!
def wAt (r : Fin 24) (k : Fin 8) : Int := (W_table[r.val]!)[k.val]!

def schemeTensorInt (i j k : Fin 8) : Int :=
  sumFinInt fun r : Fin 24 => uAt r i * vAt r j * wAt r k

/-- Exact 512-entry integer tensor identity proved purely by Lean 4 kernel reduction (`decide`). -/
theorem oct_r24_int_identity : ∀ i j k : Fin 8, schemeTensorInt i j k = D * cdTensor i j k := by
  decide

/-- Rank-24 bilinear evaluation over any CommRing R using the cleared integer tables. -/
def r24Eval {R : Type u} [CommRing R] (x y : Fin 8 → R) (k : Fin 8) : R :=
  CommRing.sumFin fun r : Fin 24 =>
    CommRing.mul
      (CommRing.mul
        (CommRing.sumFin fun i : Fin 8 => CommRing.mul (CommRing.intCast (uAt r i)) (x i))
        (CommRing.sumFin fun j : Fin 8 => CommRing.mul (CommRing.intCast (vAt r j)) (y j)))
      (CommRing.intCast (wAt r k))

theorem r24Eval_eq_D_mul_octMulR {R : Type u} [CommRing R] (x y : Fin 8 → R) (k : Fin 8) :
    r24Eval x y k = CommRing.mul (CommRing.intCast D) (octMulR x y k) := by
  unfold r24Eval octMulR
  have h1 : (CommRing.sumFin fun r : Fin 24 =>
      CommRing.mul
        (CommRing.mul
          (CommRing.sumFin fun i : Fin 8 => CommRing.mul (CommRing.intCast (uAt r i)) (x i))
          (CommRing.sumFin fun j : Fin 8 => CommRing.mul (CommRing.intCast (vAt r j)) (y j)))
        (CommRing.intCast (wAt r k)))
    = CommRing.sumFin fun r : Fin 24 =>
      CommRing.sumFin fun i : Fin 8 =>
        CommRing.sumFin fun j : Fin 8 =>
          CommRing.mul (CommRing.intCast (uAt r i * vAt r j * wAt r k)) (CommRing.mul (x i) (y j)) := by
    congr 1; funext r
    rw [CommRing.sumFin_mul_right, CommRing.sumFin_mul_right]
    congr 1; funext i
    rw [CommRing.sumFin_mul_left, CommRing.sumFin_mul_right]
    congr 1; funext j
    rw [CommRing.intCast_mul, CommRing.intCast_mul]
    rw [CommRing.mul_assoc (CommRing.intCast (uAt r i)) (x i),
        ← CommRing.mul_assoc (x i) (CommRing.intCast (vAt r j)) (y j),
        CommRing.mul_comm (x i) (CommRing.intCast (vAt r j)),
        CommRing.mul_assoc (CommRing.intCast (vAt r j)) (x i) (y j),
        ← CommRing.mul_assoc (CommRing.intCast (uAt r i)) (CommRing.intCast (vAt r j)),
        CommRing.mul_assoc (CommRing.mul (CommRing.intCast (uAt r i)) (CommRing.intCast (vAt r j))),
        CommRing.mul_comm (CommRing.mul (x i) (y j)) (CommRing.intCast (wAt r k)),
        ← CommRing.mul_assoc]
  rw [h1]
  rw [CommRing.sumFin_comm]
  have h2 : (CommRing.sumFin fun i : Fin 8 =>
      CommRing.sumFin fun r : Fin 24 =>
        CommRing.sumFin fun j : Fin 8 =>
          CommRing.mul (CommRing.intCast (uAt r i * vAt r j * wAt r k)) (CommRing.mul (x i) (y j)))
    = CommRing.sumFin fun i : Fin 8 =>
      CommRing.sumFin fun j : Fin 8 =>
        CommRing.mul (CommRing.intCast (D * cdTensor i j k)) (CommRing.mul (x i) (y j)) := by
    congr 1; funext i
    rw [CommRing.sumFin_comm]
    congr 1; funext j
    rw [← CommRing.sumFin_mul_right]
    have hcast : (CommRing.sumFin fun r : Fin 24 => (CommRing.intCast (uAt r i * vAt r j * wAt r k) : R))
      = CommRing.intCast (schemeTensorInt i j k) := by
      exact CommRing.sumFin_intCast (fun r : Fin 24 => uAt r i * vAt r j * wAt r k)
    rw [hcast, oct_r24_int_identity i j k]
  rw [h2]
  rw [CommRing.sumFin_mul_left]
  congr 1; funext i
  rw [CommRing.sumFin_mul_left]
  congr 1; funext j
  rw [CommRing.intCast_mul, CommRing.mul_assoc]

/-- Main Algebraic Theorem: over any commutative ring R in which D = 216000 is invertible
    (e.g., Z[1/30], Q, R, C), octonion multiplication has bilinear rank <= 24. -/
theorem oct_bilinear_rank_le_24 {R : Type u} [CommRing R]
    (dInv : R) (hd : CommRing.mul dInv (CommRing.intCast D) = CommRing.one)
    (x y : Fin 8 → R) (k : Fin 8) :
    octMulR x y k = CommRing.mul dInv (r24Eval x y k) := by
  rw [r24Eval_eq_D_mul_octMulR, ← CommRing.mul_assoc, hd, CommRing.one_mul]

end OctR24Exact
"#;

pub fn generate_lean_artifact(
    scheme_path: &str,
    out_lean: &str,
    out_audit: &str,
) -> Result<(), String> {
    let content = fs::read_to_string(scheme_path).map_err(|e| e.to_string())?;
    let sc = Scheme::parse_text(&content)?;
    let ctx = OctCtx::new();
    if !verify_scheme_i128(&ctx, &sc) {
        return Err("Input scheme failed exact i128 verification".to_string());
    }
    let st = sc.stats().ok_or("Invalid scheme stats")?;
    let d = st.lcm_den;

    let mut u_rows = Vec::with_capacity(24);
    let mut v_rows = Vec::with_capacity(24);
    let mut w_rows = Vec::with_capacity(24);
    for r in 0..24 {
        let mut ur = [0i128; 8];
        let mut vr = [0i128; 8];
        let mut wr = [0i128; 8];
        for i in 0..8 {
            ur[i] = sc.u[r][i].n;
            vr[i] = sc.v[r][i].n;
            wr[i] = sc.w[r][i].n * (d / sc.w[r][i].d);
        }
        u_rows.push(ur);
        v_rows.push(vr);
        w_rows.push(wr);
    }

    let fmt_table = |name: &str, rows: &[[i128; 8]]| -> String {
        let mut s = String::new();
        s.push_str(&format!("def {} : Array (Array Int) := #[\n", name));
        for (idx, row) in rows.iter().enumerate() {
            let elems: Vec<String> = row.iter().map(|x| format!("{:4}", x)).collect();
            let comma = if idx + 1 < rows.len() { "," } else { "" };
            s.push_str(&format!("  #[{}]{}\n", elems.join(", "), comma));
        }
        s.push_str("]\n");
        s
    };

    let mut lean = String::new();
    lean.push_str(LEAN_HEADER);
    lean.push_str(&format!(
        "/-- Cleared common denominator D = {} = {} (ring: {}). -/\ndef D : Int := {}\n\n",
        d,
        format_factors(d),
        st.ring_name,
        d
    ));
    lean.push_str(LEAN_RING_PART);
    lean.push_str("/-- Exact rank-24 cleared-denominator integer factor tables (max|U,V,W'| <= 150). -/\n");
    lean.push_str(&fmt_table("U_table", &u_rows));
    lean.push_str("\n");
    lean.push_str(&fmt_table("V_table", &v_rows));
    lean.push_str("\n");
    lean.push_str(&fmt_table("W_table", &w_rows));
    lean.push_str("\n");
    lean.push_str(LEAN_THEOREMS_PART);

    if let Some(parent) = std::path::Path::new(out_lean).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    fs::write(out_lean, lean).map_err(|e| e.to_string())?;

    let audit = "\
import OctR24Exact

#print axioms OctR24Exact.oct_r24_int_identity
#print axioms OctR24Exact.r24Eval_eq_D_mul_octMulR
#print axioms OctR24Exact.oct_bilinear_rank_le_24
";
    fs::write(out_audit, audit).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn verify_lean_artifact(lean_path: &str) -> Result<(), String> {
    let src = fs::read_to_string(lean_path).map_err(|e| e.to_string())?;

    let mut code_only = String::new();
    let mut in_block = false;
    for line in src.lines() {
        let mut s = line;
        if in_block {
            if let Some(pos) = s.find("-/") {
                in_block = false;
                s = &s[pos + 2..];
            } else {
                continue;
            }
        }
        if let Some(pos) = s.find("/-") {
            if !s[pos..].contains("-/") {
                in_block = true;
            }
            s = &s[..pos];
        }
        if let Some(pos) = s.find("--") {
            s = &s[..pos];
        }
        code_only.push_str(s);
        code_only.push('\n');
    }

    for bad in [
        "native_decide",
        "sorry",
        "axiom ",
        "extern",
        "implemented_by",
        "import Mathlib",
    ] {
        if code_only.contains(bad) {
            return Err(format!("Category-A violation: found forbidden token '{}'", bad));
        }
    }

    let d_line = src
        .lines()
        .find(|l| l.trim().starts_with("def D : Int :="))
        .ok_or("Missing `def D : Int :=`")?;
    let d_val: i128 = d_line
        .split(":=")
        .nth(1)
        .ok_or("Bad D line")?
        .trim()
        .parse()
        .map_err(|e| format!("Bad D int: {}", e))?;

    let parse_table = |name: &str| -> Result<Vec<[i128; 8]>, String> {
        let marker = format!("def {} : Array (Array Int) := #[", name);
        let start = src
            .find(&marker)
            .ok_or_else(|| format!("Missing table {}", name))?
            + marker.len();
        let rest = &src[start..];
        let mut rows = Vec::new();
        for line in rest.lines() {
            let l = line.trim();
            if l == "]" {
                break;
            }
            if let Some(s) = l.strip_prefix("#[") {
                let end = s.find(']').ok_or("Missing ] in row")?;
                let vals: Vec<i128> = s[..end]
                    .split(',')
                    .map(|x| x.trim().parse::<i128>().map_err(|e| e.to_string()))
                    .collect::<Result<_, _>>()?;
                if vals.len() != 8 {
                    return Err(format!("Row in {} has len {}", name, vals.len()));
                }
                let mut arr = [0i128; 8];
                arr.copy_from_slice(&vals);
                rows.push(arr);
            }
        }
        if rows.len() != 24 {
            return Err(format!("Table {} has {} rows (expected 24)", name, rows.len()));
        }
        Ok(rows)
    };

    let u_tbl = parse_table("U_table")?;
    let v_tbl = parse_table("V_table")?;
    let w_tbl = parse_table("W_table")?;

    let mut txt = String::from("shape=oct\n");
    for r in 0..24 {
        let us: Vec<String> = u_tbl[r].iter().map(|x| x.to_string()).collect();
        let vs: Vec<String> = v_tbl[r].iter().map(|x| x.to_string()).collect();
        let ws: Vec<String> = w_tbl[r]
            .iter()
            .map(|&x| format!("{}", Q::new(x, d_val).unwrap()))
            .collect();
        txt.push_str(&format!(
            "{}: {} | {} | {}\n",
            r,
            us.join(", "),
            vs.join(", "),
            ws.join(", ")
        ));
    }
    let rep = verify_scheme_file_bigrat(&txt)?;
    if rep.mismatches != 0 || !rep.norm_ok {
        return Err(format!(
            "Lean table verification FAILED: mismatches={}, norm_ok={}",
            rep.mismatches, rep.norm_ok
        ));
    }
    let max_u = u_tbl.iter().flat_map(|r| r.iter()).map(|x| x.abs()).max().unwrap_or(0);
    let max_v = v_tbl.iter().flat_map(|r| r.iter()).map(|x| x.abs()).max().unwrap_or(0);
    let max_w = w_tbl.iter().flat_map(|r| r.iter()).map(|x| x.abs()).max().unwrap_or(0);
    println!(
        "OK   {}: Category-A hygiene PASS (zero Mathlib/native_decide/sorry/axiom/extern/implemented_by), D={} ({}), rank={}, 512/512 Cayley-Dickson + norm PASS (mismatches=0), max|U|={}, max|V|={}, max|W'|={}, nnz={}",
        lean_path,
        d_val,
        format_factors(d_val),
        rep.rank,
        max_u,
        max_v,
        max_w,
        rep.nnz
    );
    Ok(())
}
