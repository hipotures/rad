import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace Ring52Orbit0007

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
  let w0 := A6 + A7
  let w1 := w0 + A8
  let w2 := A4 + A7
  let w3 := A2 - A8
  let w4 := A3 + w1
  let w5 := w4 + A4
  let w6 := w5 + A5
  let w7 := A1 + A8
  let w8 := w7 + w3
  let w9 := w8 + A5
  let w10 := w9 - A1
  let w11 := w9 + A4
  let w12 := w7 + A0
  let w13 := w2 - A4
  let w14 := A1 - w13
  let w15 := w7 - w14
  let w16 := w4 - w15
  let w17 := B7 - B8
  let w18 := B4 + B8
  let w19 := w18 - B5
  let w20 := w19 - B7
  let w21 := B3 - B6
  let w22 := B1 + B8
  let w23 := w22 - B2
  let w24 := w23 - B7
  let w25 := B1 - B4
  let w26 := w20 + B5
  let w27 := w26 - B8
  let w28 := w21 + B5
  let w29 := w28 - B8
  let w30 := w28 + B6
  let w31 := B0 + w25
  let w32 := w31 - B6
  let w33 := w32 - w21
  let w34 := w17 + B8
  let w35 := w34 + B6
  let w36 := w31 + w26
  let w37 := w36 - w24
  let w38 := w36 + w17
  let w39 := A0 * B0
  let w40 := A3 * B0
  let w41 := w4 * w31
  let w42 := w12 * w38
  let w43 := w1 * w38
  let w44 := w16 * w25
  let w45 := A0 * w37
  let w46 := A3 * w37
  let w47 := w16 * w24
  let w48 := A1 * w21
  let w49 := w11 * w30
  let w50 := w14 * w33
  let w51 := w7 * w32
  let w52 := w5 * w26
  let w53 := w9 * w28
  let w54 := A4 * B5
  let w55 := w2 * w20
  let w56 := w8 * B6
  let w57 := w3 * w35
  let w58 := w6 * w17
  let w59 := A8 * w27
  let w60 := w10 * w29
  let w61 := A5 * B8
  let w62 := w48 - w51
  let w63 := w62 - w59
  let w64 := w45 - w60
  let w65 := w64 - w61
  let w66 := w49 + w65
  let w67 := w66 - w54
  let w68 := w52 + w61
  let w69 := w68 + w58
  let w70 := w41 + w67
  let w71 := w70 + w69
  let w72 := w47 + w55
  let w73 := w72 + w58
  let w74 := w59 - w44
  let w75 := w74 - w69
  let w76 := w50 + w63
  let w77 := w76 + w71
  let w78 := w46 + w61
  let w79 := w78 + w66
  let w80 := w71 - w43
  let w81 := w40 + w67
  let w82 := w53 + w56
  let w83 := w82 + w65
  let w84 := w42 + w57
  let w85 := w84 + w63
  let w86 := w39 + w48
  let w87 := w86 + w56
  let w88 := w85 - w87
  let w89 := w83 - w87
  let w90 := w81 - w83
  let w91 := w80 - w81
  let w92 := w79 - w81
  let w93 := w75 + w77
  let w94 := w93 - w81
  let w95 := w81 - w75
  let w96 := w95 - w80
  let w97 := w81 - w73
  let w98 := w97 - w75
  let w99 := w98 - w79
  let C0 := w87
  let C1 := w88
  let C2 := w89
  let C3 := w90
  let C4 := w91
  let C5 := w92
  let C6 := w94
  let C7 := w96
  let C8 := w99
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring52Orbit0007

#print axioms Ring52Orbit0007.correct
