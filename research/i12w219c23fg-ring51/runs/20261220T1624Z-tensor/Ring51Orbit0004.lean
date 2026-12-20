import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace Ring51Orbit0004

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
  let w0 := A4 + A8
  let w1 := w0 - A5
  let w2 := A3 + A5
  let w3 := w2 - A4
  let w4 := A3 + A7
  let w5 := w4 - A6
  let w6 := A1 + A7
  let w7 := w6 - A2
  let w8 := A0 - A1
  let w9 := w8 - A4
  let w10 := w3 + w1
  let w11 := w10 - A8
  let w12 := A2 + A4
  let w13 := w12 + w3
  let w14 := w7 + A2
  let w15 := w12 + w9
  let w16 := w15 + w7
  let w17 := w16 - w5
  let w18 := w16 - A7
  let w19 := w17 + w10
  let w20 := w19 - w7
  let w21 := B6 + B8
  let w22 := B6 + B7
  let w23 := B4 + B7
  let w24 := w23 - B5
  let w25 := w24 - B8
  let w26 := B3 + B4
  let w27 := w26 + B6
  let w28 := w27 + B7
  let w29 := B2 - B8
  let w30 := B1 + B4
  let w31 := B0 - B6
  let w32 := w25 + B5
  let w33 := w32 + B8
  let w34 := w32 + w21
  let w35 := w34 - w22
  let w36 := w31 + w21
  let w37 := w36 - B8
  let w38 := w36 + w29
  let w39 := w38 + B5
  let w40 := w39 - w37
  let w41 := w28 - w34
  let w42 := w41 + w39
  let w43 := w30 - w34
  let w44 := w43 + w37
  let w45 := w16 * w39
  let w46 := w10 * w36
  let w47 := w19 * w37
  let w48 := w18 * w30
  let w49 := w11 * w44
  let w50 := w17 * w44
  let w51 := w18 * w40
  let w52 := w11 * w29
  let w53 := w5 * w38
  let w54 := w14 * w28
  let w55 := A4 * w28
  let w56 := A7 * w42
  let w57 := w15 * w35
  let w58 := w12 * w32
  let w59 := w7 * w34
  let w60 := w9 * B5
  let w61 := A4 * w25
  let w62 := w1 * w21
  let w63 := A8 * w31
  let w64 := A2 * w33
  let w65 := w3 * w22
  let w66 := w20 * w22
  let w67 := w13 * B8
  let w68 := w54 - w59
  let w69 := w68 - w64
  let w70 := w45 + w69
  let w71 := w70 - w56
  let w72 := w71 - w60
  let w73 := w64 + w72
  let w74 := w73 - w58
  let w75 := w74 + w55
  let w76 := w75 - w62
  let w77 := w46 + w76
  let w78 := w77 - w63
  let w79 := w56 - w53
  let w80 := w79 - w76
  let w81 := w50 + w66
  let w82 := w81 + w54
  let w83 := w82 + w49
  let w84 := w47 + w69
  let w85 := w84 - w63
  let w86 := w52 + w78
  let w87 := w65 + w55
  let w88 := w87 + w49
  let w89 := w78 - w67
  let w90 := w89 - w72
  let w91 := w61 + w74
  let w92 := w48 + w64
  let w93 := w92 - w57
  let w94 := w71 - w51
  let w95 := w91 - w94
  let w96 := w88 - w90
  let w97 := w86 - w90
  let w98 := w97 - w91
  let w99 := w85 - w94
  let w100 := w83 - w85
  let w101 := w100 - w93
  let w102 := w80 + w86
  let w103 := w102 + w94
  let w104 := w103 - w85
  let C0 := w94
  let C1 := w93
  let C2 := w95
  let C3 := w90
  let C4 := w96
  let C5 := w98
  let C6 := w99
  let C7 := w101
  let C8 := w104
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring51Orbit0004

#print axioms Ring51Orbit0004.correct
