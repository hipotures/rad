import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace Ring52Converted0007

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
  let w0 := A3 + A6
  let w1 := A2 - A8
  let w2 := A7 + A4
  let w3 := A1 - A7
  let w4 := A1 + A8
  let w5 := w4 + w1
  let w6 := w5 + A5
  let w7 := w6 - A1
  let w8 := w6 + A4
  let w9 := w4 + A0
  let w10 := w4 - w3
  let w11 := w10 + w0
  let w12 := w11 - A3
  let w13 := w11 + A4
  let w14 := w13 + A5
  let w15 := B4 - B7
  let w16 := B3 - B6
  let w17 := B1 - B4
  let w18 := B0 + B2
  let w19 := B7 - B8
  let w20 := B7 + B6
  let w21 := w15 + B8
  let w22 := w21 - B5
  let w23 := w16 + B5
  let w24 := w23 - B8
  let w25 := w23 + B6
  let w26 := B0 + w17
  let w27 := w26 - B6
  let w28 := w27 - w16
  let w29 := w26 + w21
  let w30 := w29 - w18
  let w31 := w29 + w19
  let w32 := A0 * B0
  let w33 := A3 * B0
  let w34 := w11 * w26
  let w35 := w9 * w31
  let w36 := w12 * w31
  let w37 := w0 * w17
  let w38 := A0 * w18
  let w39 := A3 * w18
  let w40 := w0 * w30
  let w41 := A1 * w16
  let w42 := w8 * w25
  let w43 := w3 * w28
  let w44 := w4 * w27
  let w45 := w13 * w21
  let w46 := w6 * w23
  let w47 := A4 * B5
  let w48 := w2 * w22
  let w49 := w5 * B6
  let w50 := w1 * w20
  let w51 := w14 * w19
  let w52 := A8 * w15
  let w53 := w7 * w24
  let w54 := A5 * B8
  let w55 := w41 - w44
  let w56 := w55 - w52
  let w57 := w46 + w49
  let w58 := w33 - w47
  let w59 := w52 - w37
  let w60 := w33 - w34
  let w61 := w60 - w59
  let w62 := w45 + w54
  let w63 := w62 - w59
  let w64 := w63 - w40
  let w65 := w64 - w48
  let w66 := w43 + w56
  let w67 := w66 - w61
  let w68 := w39 + w54
  let w69 := w68 - w58
  let w70 := w36 + w61
  let w71 := w51 + w63
  let w72 := w42 + w58
  let w73 := w72 - w57
  let w74 := w38 + w57
  let w75 := w74 - w53
  let w76 := w75 - w54
  let w77 := w35 + w50
  let w78 := w77 + w56
  let w79 := w32 + w41
  let w80 := w79 + w49
  let w81 := w78 - w80
  let w82 := w76 - w80
  let w83 := w71 - w70
  let w84 := w65 - w69
  let C0 := w80
  let C1 := w81
  let C2 := w82
  let C3 := w73
  let C4 := w83
  let C5 := w69
  let C6 := w67
  let C7 := w70
  let C8 := w84
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring52Converted0007

#print axioms Ring52Converted0007.correct
