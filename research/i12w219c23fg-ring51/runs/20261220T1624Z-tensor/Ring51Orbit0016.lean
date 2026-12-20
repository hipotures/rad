import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace Ring51Orbit0016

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
  let w6 := A2 - A3
  let w7 := w6 - A5
  let w8 := A1 + A7
  let w9 := w8 - A2
  let w10 := A0 + A4
  let w11 := w10 - A1
  let w12 := w3 + w1
  let w13 := w12 - A8
  let w14 := w7 + w3
  let w15 := w14 + A4
  let w16 := w15 + w9
  let w17 := w14 + w11
  let w18 := w17 + w9
  let w19 := w18 - w5
  let w20 := w18 - A7
  let w21 := w19 + w12
  let w22 := w21 - w9
  let w23 := B6 + B8
  let w24 := B6 + B7
  let w25 := B4 + B7
  let w26 := w25 - B5
  let w27 := w26 - B8
  let w28 := B3 + B4
  let w29 := w28 + B6
  let w30 := w29 + B7
  let w31 := B2 - B8
  let w32 := B1 + B4
  let w33 := B0 - B6
  let w34 := w27 + B5
  let w35 := w34 + B8
  let w36 := w34 + w23
  let w37 := w36 - w24
  let w38 := w33 + w23
  let w39 := w38 - B8
  let w40 := w38 + w31
  let w41 := w40 + B5
  let w42 := w41 - w39
  let w43 := w32 - w42
  let w44 := w41 - w36
  let w45 := w44 + w30
  let w46 := w44 + w43
  let w47 := w18 * w41
  let w48 := w12 * w38
  let w49 := w21 * w39
  let w50 := w20 * w32
  let w51 := w13 * w46
  let w52 := w19 * w46
  let w53 := w20 * w42
  let w54 := w13 * w31
  let w55 := w5 * w40
  let w56 := w16 * w30
  let w57 := A4 * w30
  let w58 := A7 * w45
  let w59 := w17 * w37
  let w60 := w14 * w34
  let w61 := w9 * w36
  let w62 := w11 * B5
  let w63 := A4 * w27
  let w64 := w1 * w23
  let w65 := A8 * w33
  let w66 := w15 * w35
  let w67 := w3 * w24
  let w68 := w22 * w24
  let w69 := w7 * B8
  let w70 := w56 - w61
  let w71 := w70 - w66
  let w72 := w47 + w71
  let w73 := w72 - w58
  let w74 := w73 - w62
  let w75 := w57 - w64
  let w76 := w75 - w63
  let w77 := w48 + w76
  let w78 := w77 - w65
  let w79 := w58 - w55
  let w80 := w79 - w76
  let w81 := w52 + w68
  let w82 := w81 + w56
  let w83 := w82 + w51
  let w84 := w49 + w71
  let w85 := w84 - w65
  let w86 := w54 + w78
  let w87 := w67 + w57
  let w88 := w87 + w51
  let w89 := w69 + w74
  let w90 := w89 + w78
  let w91 := w66 + w74
  let w92 := w91 - w60
  let w93 := w92 - w63
  let w94 := w50 + w66
  let w95 := w94 - w59
  let w96 := w73 - w53
  let w97 := w93 - w96
  let w98 := w90 - w93
  let w99 := w88 + w93
  let w100 := w99 - w90
  let w101 := w86 + w93
  let w102 := w101 - w90
  let w103 := w85 - w96
  let w104 := w83 - w85
  let w105 := w104 - w95
  let w106 := w80 + w86
  let w107 := w106 + w96
  let w108 := w107 - w85
  let C0 := w96
  let C1 := w95
  let C2 := w97
  let C3 := w98
  let C4 := w100
  let C5 := w102
  let C6 := w103
  let C7 := w105
  let C8 := w108
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring51Orbit0016

#print axioms Ring51Orbit0016.correct
