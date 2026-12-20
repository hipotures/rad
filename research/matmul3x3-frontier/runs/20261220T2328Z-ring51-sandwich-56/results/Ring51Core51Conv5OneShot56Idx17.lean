import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace Ring51Core51Conv5OneShot56Idx17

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
  let w0 := A3 + A4
  let w1 := A7 - A8
  let w2 := A5 - A8
  let w3 := w0 - A7
  let w4 := w3 - w2
  let w5 := w4 - A3
  let w6 := w3 - A6
  let w7 := A2 - A8
  let w8 := w7 + A7
  let w9 := A1 - w8
  let w10 := A1 - w5
  let w11 := w10 - A2
  let w12 := w10 - w2
  let w13 := A0 + A1
  let w14 := B6 - B8
  let w15 := B3 + B4
  let w16 := B2 - B5
  let w17 := B3 + w14
  let w18 := w17 + B8
  let w19 := w17 + w16
  let w20 := w19 - B2
  let w21 := B1 - w15
  let w22 := w21 + w19
  let w23 := w22 - w14
  let w24 := w23 - B7
  let w25 := w24 - w16
  let w26 := w24 - B8
  let w27 := w22 - w26
  let w28 := w21 + B0
  let w29 := w13 * B1
  let w30 := w13 * B2
  let w31 := A1 * w16
  let w32 := A0 * B0
  let w33 := A2 * B8
  let w34 := w6 * B1
  let w35 := w6 * B2
  let w36 := w12 * w25
  let w37 := w2 * w26
  let w38 := w5 * w23
  let w39 := w10 * w24
  let w40 := w11 * B7
  let w41 := w0 * w15
  let w42 := w0 * w20
  let w43 := A3 * w28
  let w44 := w3 * w19
  let w45 := A6 * B0
  let w46 := w4 * w22
  let w47 := A5 * w27
  let w48 := w7 * w18
  let w49 := w1 * w14
  let w50 := w8 * w17
  let w51 := w9 * B3
  let w52 := w50 + w33
  let w53 := w52 - w49
  let w54 := w31 - w39
  let w55 := w54 - w38
  let w56 := w53 - w48
  let w57 := w36 + w55
  let w58 := w44 + w56
  let w59 := w58 - w37
  let w60 := w59 - w57
  let w61 := w60 - w46
  let w62 := w49 - w42
  let w63 := w58 + w62
  let w64 := w63 - w35
  let w65 := w34 + w57
  let w66 := w45 + w56
  let w67 := w41 + w47
  let w68 := w67 - w61
  let w69 := w43 + w61
  let w70 := w30 + w33
  let w71 := w70 - w31
  let w72 := w29 + w55
  let w73 := w72 - w40
  let w74 := w32 + w51
  let w75 := w74 + w53
  let w76 := w60 + w62
  let w77 := w76 - w38
  let w78 := w68 - w65
  let C0 := w75
  let C1 := w73
  let C2 := w71
  let C3 := w69
  let C4 := w68
  let C5 := w77
  let C6 := w66
  let C7 := w78
  let C8 := w64
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring51Core51Conv5OneShot56Idx17

#print axioms Ring51Core51Conv5OneShot56Idx17.correct
