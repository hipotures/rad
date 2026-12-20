import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace Ring51Core51Conv5OneShot56Idx7814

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
  let w0 := A6 + A8
  let w1 := A4 + A7
  let w2 := A4 + A5
  let w3 := A2 - w2
  let w4 := w3 + A4
  let w5 := w3 + A1
  let w6 := w5 + w1
  let w7 := w6 - w4
  let w8 := w7 + w0
  let w9 := w8 - A1
  let w10 := w8 + A2
  let w11 := w10 + A0
  let w12 := w6 - w10
  let w13 := w12 + A6
  let w14 := A3 - w12
  let w15 := B7 + B8
  let w16 := B5 - w15
  let w17 := w16 + B7
  let w18 := w16 + B4
  let w19 := B1 - B7
  let w20 := B0 - B6
  let w21 := w20 - w17
  let w22 := w21 + B5
  let w23 := w22 - B2
  let w24 := B3 - w18
  let w25 := w24 - B6
  let w26 := w25 - B7
  let w27 := w24 - w15
  let w28 := w26 + B4
  let w29 := w5 * B5
  let w30 := w4 * w17
  let w31 := A0 * B2
  let w32 := A0 * B1
  let w33 := A3 * B2
  let w34 := A3 * B1
  let w35 := w2 * w15
  let w36 := A2 * B7
  let w37 := A1 * B4
  let w38 := w3 * w16
  let w39 := A4 * w18
  let w40 := A6 * w23
  let w41 := A6 * w19
  let w42 := w9 * w27
  let w43 := w10 * w22
  let w44 := w11 * B0
  let w45 := w8 * w26
  let w46 := w13 * w20
  let w47 := w0 * w25
  let w48 := w14 * B0
  let w49 := w7 * w28
  let w50 := w6 * w21
  let w51 := w1 * B3
  let w52 := w30 - w38
  let w53 := w52 - w36
  let w54 := w35 + w53
  let w55 := w29 + w54
  let w56 := w55 - w30
  let w57 := w45 + w37
  let w58 := w57 - w49
  let w59 := w58 - w42
  let w60 := w56 + w59
  let w61 := w60 - w43
  let w62 := w50 + w30
  let w63 := w62 + w61
  let w64 := w59 - w40
  let w65 := w41 + w47
  let w66 := w65 - w58
  let w67 := w46 - w63
  let w68 := w33 + w54
  let w69 := w34 + w39
  let w70 := w69 - w53
  let w71 := w48 + w51
  let w72 := w71 + w63
  let w73 := w31 + w56
  let w74 := w32 + w37
  let w75 := w74 + w36
  let w76 := w44 + w49
  let w77 := w76 + w61
  let w78 := w64 + w67
  let C0 := w77
  let C1 := w75
  let C2 := w73
  let C3 := w72
  let C4 := w70
  let C5 := w68
  let C6 := w67
  let C7 := w66
  let C8 := w78
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring51Core51Conv5OneShot56Idx7814

#print axioms Ring51Core51Conv5OneShot56Idx7814.correct
