import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

/-!
# 51 additions per recursive step for rank-23 3x3 multiplication (class i12w219c23fg, Model 12)

Closes the open `i12w219c23fg` row from arXiv:2611.12907v1 with a ring-valid witness
over any non-commutative ring `R`:
- A leg: 11 counted additions (d=20 floor-achieving leg; convA = 5)
- B leg: 13 counted additions (2 helpers)
- C leg (Tellegen transpose): 13 + (23 - 9) = 27 counted additions (convC = 3)
Total counted additions per recursive step: 11 + 13 + 27 = 51.

Generated and symbolically verified over Z<A,B> by `code/verify_and_emit_lean.py`.
Note: not compiled locally (no `lean`/`lake` toolchain installed on host).
-/

namespace Ring51I12w219c23fg

variable {R : Type _} [Ring R]

set_option maxHeartbeats 1600000 in
theorem correct
    (a00 a01 a02 a10 a11 a12 a20 a21 a22
     b00 b01 b02 b10 b11 b12 b20 b21 b22 : R)
    (ab0 ab1 ab2 ab3 ab4 ab5 ab6 ab7 ab8 aw0
     aw1 aw2 aw3 aw4 aw5 aw6 aw7 aw8 aw9 aw10
     bb0 bb1 bb2 bb3 bb4 bb5 bb6 bb7 bb8 bw0
     bw1 bw2 bw3 bw4 bw5 bw6 bw7 bw8 bw9 bw10
     bw11 bw12 m1 m2 m3 m4 m5 m6 m7 m8
     m9 m10 m11 m12 m13 m14 m15 m16 m17 m18
     m19 m20 m21 m22 m23 z0 z1 z2 z3 z4
     z5 z6 z7 z8 z9 z10 z11 z12 z13 z14
     z15 z16 z17 z18 z19 z20 z21 z22 z23 z24
     z25 z26 c11 c12 c13 c21 c22 c23 c31 c32
     c33 : R)
    (hab0 : ab0 = a00)
    (hab1 : ab1 = a10)
    (hab2 : ab2 = a00 - a10 + a20)
    (hab3 : ab3 = a01 + a21)
    (hab4 : ab4 = a11)
    (hab5 : ab5 = a21)
    (hab6 : ab6 = a11 + a12 - a22)
    (hab7 : ab7 = a22)
    (hab8 : ab8 = a02)
    (haw0 : aw0 = ab0 + ab5)
    (haw1 : aw1 = ab1 - ab7)
    (haw2 : aw2 = ab2 - aw0)
    (haw3 : aw3 = ab2 + aw1)
    (haw4 : aw4 = ab3 + ab8)
    (haw5 : aw5 = ab4 + ab8)
    (haw6 : aw6 = ab6 - aw1)
    (haw7 : aw7 = aw0 - aw4)
    (haw8 : aw8 = aw3 - aw4)
    (haw9 : aw9 = aw5 - aw6)
    (haw10 : aw10 = aw5 + aw7)
    (hbb0 : bb0 = b00 + b22)
    (hbb1 : bb1 = b01 + b11)
    (hbb2 : bb2 = b02 + b12)
    (hbb3 : bb3 = b10 - b11 - b20 + b21)
    (hbb4 : bb4 = b11)
    (hbb5 : bb5 = b12)
    (hbb6 : bb6 = b11 - b12 - b21 + b22)
    (hbb7 : bb7 = b20 - b22)
    (hbb8 : bb8 = b11 - b21)
    (hbw0 : bw0 = bb0 + bb7)
    (hbw1 : bw1 = bb5 + bb6)
    (hbw2 : bw2 = bb7 + bw1)
    (hbw3 : bw3 = bb4 - bw2)
    (hbw4 : bw4 = bb8 - bw1)
    (hbw5 : bw5 = bb0 + bw4)
    (hbw6 : bw6 = bb2 - bw5)
    (hbw7 : bw7 = bb5 - bw6)
    (hbw8 : bw8 = bb0 - bw7)
    (hbw9 : bw9 = bb1 - bb2)
    (hbw10 : bw10 = bw2 - bw6)
    (hbw11 : bw11 = bb3 + bw10)
    (hbw12 : bw12 = bw9 - bw10)
    (hm1 : m1 = aw0 * bw6)
    (hm2 : m2 = aw1 * bb0)
    (hm3 : m3 = aw3 * bw5)
    (hm4 : m4 = ab0 * bb1)
    (hm5 : m5 = ab1 * bw12)
    (hm6 : m6 = ab2 * bw12)
    (hm7 : m7 = ab0 * bb2)
    (hm8 : m8 = ab1 * bw8)
    (hm9 : m9 = aw2 * bw7)
    (hm10 : m10 = ab3 * bb3)
    (hm11 : m11 = ab4 * bb3)
    (hm12 : m12 = ab5 * bw11)
    (hm13 : m13 = aw7 * bb4)
    (hm14 : m14 = aw5 * bw1)
    (hm15 : m15 = aw4 * bw2)
    (hm16 : m16 = aw10 * bb5)
    (hm17 : m17 = ab4 * bb6)
    (hm18 : m18 = ab6 * bb7)
    (hm19 : m19 = ab7 * bw0)
    (hm20 : m20 = ab8 * bb8)
    (hm21 : m21 = aw6 * bw3)
    (hm22 : m22 = aw8 * bw3)
    (hm23 : m23 = aw9 * bw4)
    (hz0 : z0 = m3 + m19)
    (hz1 : z1 = m14 - m20)
    (hz2 : z2 = z1 - m17)
    (hz3 : z3 = m23 + z2)
    (hz4 : z4 = m2 + m19)
    (hz5 : z5 = z4 + z3)
    (hz6 : z6 = m18 + m17)
    (hz7 : z7 = z6 + z5)
    (hz8 : z8 = m1 + z0)
    (hz9 : z9 = z8 - m7)
    (hz10 : z10 = m15 + z0)
    (hz11 : z11 = z10 - m20)
    (hz12 : z12 = m4 - m13)
    (hz13 : z13 = z12 - m20)
    (hz14 : z14 = m6 + m5)
    (hz15 : z15 = z14 + z11)
    (hz16 : z16 = z15 - m22)
    (hz17 : z17 = m8 + z3)
    (hz18 : z18 = z9 - m9)
    (hz19 : z19 = z18 - z5)
    (hz20 : z20 = m10 + z11)
    (hz21 : z21 = m11 + z7)
    (hz22 : z22 = m12 + z9)
    (hz23 : z23 = z2 + m7)
    (hz24 : z24 = z23 - m16)
    (hz25 : z25 = m21 + z7)
    (hz26 : z26 = z25 + m5)
    (hc11 : c11 = z20 - z22)
    (hc12 : c12 = z13)
    (hc13 : c13 = z24)
    (hc21 : c21 = z21)
    (hc22 : c22 = z26)
    (hc23 : c23 = z17)
    (hc31 : c31 = z22)
    (hc32 : c32 = z16 - z13)
    (hc33 : c33 = z17 + z19) :
      c11 = a00 * b00 + a01 * b10 + a02 * b20 ∧
      c12 = a00 * b01 + a01 * b11 + a02 * b21 ∧
      c13 = a00 * b02 + a01 * b12 + a02 * b22 ∧
      c21 = a10 * b00 + a11 * b10 + a12 * b20 ∧
      c22 = a10 * b01 + a11 * b11 + a12 * b21 ∧
      c23 = a10 * b02 + a11 * b12 + a12 * b22 ∧
      c31 = a20 * b00 + a21 * b10 + a22 * b20 ∧
      c32 = a20 * b01 + a21 * b11 + a22 * b21 ∧
      c33 = a20 * b02 + a21 * b12 + a22 * b22 := by
  subst_vars
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> noncomm_ring

def rank23_add51_scheme (A B : Matrix (Fin 3) (Fin 3) R) :
    Matrix (Fin 3) (Fin 3) R :=
  -- A-side basis change (UNCOUNTED, convA = 5)
  let ab0 := A 0 0
  let ab1 := A 1 0
  let ab2 := A 0 0 - A 1 0 + A 2 0
  let ab3 := A 0 1 + A 2 1
  let ab4 := A 1 1
  let ab5 := A 2 1
  let ab6 := A 1 1 + A 1 2 - A 2 2
  let ab7 := A 2 2
  let ab8 := A 0 2
  -- A-side chain: 11 COUNTED additions
  let aw0 := ab0 + ab5
  let aw1 := ab1 - ab7
  let aw2 := ab2 - aw0
  let aw3 := ab2 + aw1
  let aw4 := ab3 + ab8
  let aw5 := ab4 + ab8
  let aw6 := ab6 - aw1
  let aw7 := aw0 - aw4
  let aw8 := aw3 - aw4
  let aw9 := aw5 - aw6
  let aw10 := aw5 + aw7
  -- B-side basis change (UNCOUNTED, <=11 naive / <=9 CSE)
  let bb0 := B 0 0 + B 2 2
  let bb1 := B 0 1 + B 1 1
  let bb2 := B 0 2 + B 1 2
  let bb3 := B 1 0 - B 1 1 - B 2 0 + B 2 1
  let bb4 := B 1 1
  let bb5 := B 1 2
  let bb6 := B 1 1 - B 1 2 - B 2 1 + B 2 2
  let bb7 := B 2 0 - B 2 2
  let bb8 := B 1 1 - B 2 1
  -- B-side chain: 13 COUNTED additions
  let bw0 := bb0 + bb7
  let bw1 := bb5 + bb6
  let bw2 := bb7 + bw1
  let bw3 := bb4 - bw2
  let bw4 := bb8 - bw1
  let bw5 := bb0 + bw4
  let bw6 := bb2 - bw5
  let bw7 := bb5 - bw6
  let bw8 := bb0 - bw7
  let bw9 := bb1 - bb2
  let bw10 := bw2 - bw6
  let bw11 := bb3 + bw10
  let bw12 := bw9 - bw10
  -- 23 products (A left, B right; valid over non-commutative Ring R)
  let m1 := aw0 * bw6
  let m2 := aw1 * bb0
  let m3 := aw3 * bw5
  let m4 := ab0 * bb1
  let m5 := ab1 * bw12
  let m6 := ab2 * bw12
  let m7 := ab0 * bb2
  let m8 := ab1 * bw8
  let m9 := aw2 * bw7
  let m10 := ab3 * bb3
  let m11 := ab4 * bb3
  let m12 := ab5 * bw11
  let m13 := aw7 * bb4
  let m14 := aw5 * bw1
  let m15 := aw4 * bw2
  let m16 := aw10 * bb5
  let m17 := ab4 * bb6
  let m18 := ab6 * bb7
  let m19 := ab7 * bw0
  let m20 := ab8 * bb8
  let m21 := aw6 * bw3
  let m22 := aw8 * bw3
  let m23 := aw9 * bw4
  -- output stage: 27 COUNTED additions (13 + (23-9) Tellegen transpose)
  let z0 := m3 + m19
  let z1 := m14 - m20
  let z2 := z1 - m17
  let z3 := m23 + z2
  let z4 := m2 + m19
  let z5 := z4 + z3
  let z6 := m18 + m17
  let z7 := z6 + z5
  let z8 := m1 + z0
  let z9 := z8 - m7
  let z10 := m15 + z0
  let z11 := z10 - m20
  let z12 := m4 - m13
  let z13 := z12 - m20
  let z14 := m6 + m5
  let z15 := z14 + z11
  let z16 := z15 - m22
  let z17 := m8 + z3
  let z18 := z9 - m9
  let z19 := z18 - z5
  let z20 := m10 + z11
  let z21 := m11 + z7
  let z22 := m12 + z9
  let z23 := z2 + m7
  let z24 := z23 - m16
  let z25 := m21 + z7
  let z26 := z25 + m5
  -- output basis change (UNCOUNTED, convC = 3)
  let c11 := z20 - z22
  let c12 := z13
  let c13 := z24
  let c21 := z21
  let c22 := z26
  let c23 := z17
  let c31 := z22
  let c32 := z16 - z13
  let c33 := z17 + z19
  !![c11, c12, c13;
     c21, c22, c23;
     c31, c32, c33]

set_option maxHeartbeats 1600000 in
set_option linter.flexible false in
theorem rank23_add51_scheme_eq_mul (A B : Matrix (Fin 3) (Fin 3) R) :
    rank23_add51_scheme A B = A * B := by
  simp only [rank23_add51_scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring51I12w219c23fg

#print axioms Ring51I12w219c23fg.correct
#print axioms Ring51I12w219c23fg.rank23_add51_scheme_eq_mul
