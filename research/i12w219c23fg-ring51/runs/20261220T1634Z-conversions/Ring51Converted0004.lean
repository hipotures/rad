import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace Ring51Converted0004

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
  let w2 := A3 + A7
  let w3 := w2 - A6
  let w4 := A1 + A7
  let w5 := A3 + A8
  let w6 := w5 - w1
  let w7 := A2 + A4
  let w8 := w7 + w6
  let w9 := w4 - A2
  let w10 := A0 + A7
  let w11 := w10 - w9
  let w12 := w11 - w7
  let w13 := w10 - w3
  let w14 := w13 + w5
  let w15 := w14 - w9
  let w16 := B6 + B8
  let w17 := B6 + B7
  let w18 := B2 - B8
  let w19 := B1 + B4
  let w20 := B4 + w17
  let w21 := w20 - w16
  let w22 := w21 - B5
  let w23 := w21 + B8
  let w24 := w20 + B3
  let w25 := B0 + B8
  let w26 := w25 - w16
  let w27 := w25 + w18
  let w28 := w27 + B5
  let w29 := w28 - B0
  let w30 := w28 + B3
  let w31 := w19 - w20
  let w32 := w31 + B0
  let w33 := w10 * w28
  let w34 := w5 * w25
  let w35 := w14 * B0
  let w36 := A0 * w19
  let w37 := A3 * w32
  let w38 := w13 * w32
  let w39 := A0 * w29
  let w40 := A3 * w18
  let w41 := w3 * w27
  let w42 := w4 * w24
  let w43 := A4 * w24
  let w44 := A7 * w30
  let w45 := w11 * B4
  let w46 := w7 * w21
  let w47 := w9 * w20
  let w48 := w12 * B5
  let w49 := A4 * w22
  let w50 := w1 * w16
  let w51 := A8 * w26
  let w52 := A2 * w23
  let w53 := w6 * w17
  let w54 := w15 * w17
  let w55 := w8 * B8
  let w56 := w35 - w51
  let w57 := w56 - w47
  let w58 := w57 - w52
  let w59 := w56 + w39
  let w60 := w59 - w33
  let w61 := w52 + w49
  let w62 := w61 - w46
  let w63 := w62 - w55
  let w64 := w34 + w63
  let w65 := w64 - w51
  let w66 := w65 - w50
  let w67 := w66 - w49
  let w68 := w65 - w41
  let w69 := w68 - w60
  let w70 := w38 + w54
  let w71 := w70 + w37
  let w72 := w71 - w58
  let w73 := w40 - w63
  let w74 := w53 + w37
  let w75 := w74 - w67
  let w76 := w43 + w67
  let w77 := w39 + w62
  let w78 := w77 - w48
  let w79 := w36 + w52
  let w80 := w79 - w45
  let w81 := w44 + w60
  let w82 := w42 + w58
  let w83 := w82 - w81
  let w84 := w72 - w80
  let w85 := w69 + w73
  let C0 := w83
  let C1 := w80
  let C2 := w78
  let C3 := w76
  let C4 := w75
  let C5 := w73
  let C6 := w81
  let C7 := w84
  let C8 := w85
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring51Converted0004

#print axioms Ring51Converted0004.correct
