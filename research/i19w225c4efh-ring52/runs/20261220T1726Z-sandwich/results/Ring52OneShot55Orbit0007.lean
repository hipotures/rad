import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace Ring52OneShot55Orbit0007

variable {R : Type*} [Ring R]

def scheme (A B : Matrix (Fin 3) (Fin 3) R) : Matrix (Fin 3) (Fin 3) R :=
  let A0 := A 0 0
  let A1 := A 0 1
  let A2 := A 0 2
  let A3 := A 1 0
  let A4 := A 1 1
  let A5 := A 1 2
  let A6 := A 2 0
  let A7 := A 2 1
  let A8 := A 2 2
  let B0 := B 0 0
  let B1 := B 0 1
  let B2 := B 0 2
  let B3 := B 1 0
  let B4 := B 1 1
  let B5 := B 1 2
  let B6 := B 2 0
  let B7 := B 2 1
  let B8 := B 2 2
  let w0 := A4 - A5
  let w1 := A7 + A6
  let w2 := w0 - w1
  let w3 := w2 + A5
  let w4 := w3 + A3
  let w5 := A1 + w0
  let w6 := w5 - A2
  let w7 := w5 + A5
  let w8 := w6 + A8
  let w9 := w7 - w8
  let w10 := w8 - A7
  let w11 := A1 - w10
  let w12 := A2 - w11
  let w13 := w11 + A0
  let w14 := B6 - B7
  let w15 := B4 - B5
  let w16 := w15 + B7
  let w17 := w16 - B8
  let w18 := w17 + w14
  let w19 := w18 - w15
  let w20 := w16 + B5
  let w21 := B3 - B4
  let w22 := B0 - w21
  let w23 := w22 - B1
  let w24 := w22 - w18
  let w25 := w24 - B2
  let w26 := w24 - B5
  let w27 := w26 - B8
  let w28 := A0 * B2
  let w29 := A3 * B2
  let w30 := w3 * w24
  let w31 := w13 * B0
  let w32 := w4 * B0
  let w33 := A6 * w25
  let w34 := A0 * B1
  let w35 := A3 * B1
  let w36 := A6 * w23
  let w37 := A2 * B8
  let w38 := w7 * w20
  let w39 := w9 * w27
  let w40 := w11 * w26
  let w41 := w2 * w18
  let w42 := w5 * w16
  let w43 := A5 * w17
  let w44 := A8 * w14
  let w45 := A1 * B5
  let w46 := w10 * B3
  let w47 := w1 * w21
  let w48 := w12 * w19
  let w49 := w6 * B7
  let w50 := w0 * w15
  let w51 := w37 + w48
  let w52 := w51 - w40
  let w53 := w42 + w45
  let w54 := w53 - w50
  let w55 := w38 - w54
  let w56 := w55 - w43
  let w57 := w56 - w50
  let w58 := w39 + w52
  let w59 := w57 + w58
  let w60 := w59 - w30
  let w61 := w50 + w60
  let w62 := w61 - w41
  let w63 := w60 - w33
  let w64 := w63 - w48
  let w65 := w62 - w36
  let w66 := w65 - w44
  let w67 := w29 + w57
  let w68 := w35 + w55
  let w69 := w32 - w58
  let w70 := w47 + w62
  let w71 := w28 + w37
  let w72 := w71 + w45
  let w73 := w34 + w54
  let w74 := w73 - w49
  let w75 := w31 + w46
  let w76 := w75 + w52
  let w77 := w69 + w70
  let C0 := w76
  let C1 := w74
  let C2 := w72
  let C3 := w77
  let C4 := w68
  let C5 := w67
  let C6 := w70
  let C7 := w66
  let C8 := w64
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    (first | noncomm_ring | exact add_right_comm _ _ _)

end Ring52OneShot55Orbit0007

#print axioms Ring52OneShot55Orbit0007.correct
