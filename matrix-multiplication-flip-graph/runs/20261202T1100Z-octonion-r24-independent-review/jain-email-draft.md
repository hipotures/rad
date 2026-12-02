# Draft email to Hardik Jain (not sent)

Send only after the user has accepted the paper and the Zenodo DOI exists. Replace the
placeholders in angle brackets.

---

**Subject:** Real rank of octonion multiplication: an S3-symmetric rank-24 decomposition

Dear Dr. Jain,

I read your paper *Bounds on the real tensor rank of octonion multiplication* (arXiv:2608.16649)
with great interest. Your rank-25 Krawczyk certificate and the Lean formalization of the lower
bound 18 motivated two notes of mine. I would be grateful for your opinion on them.

The first note (doi:10.5281/zenodo.24688614) gives an explicit rank-25 decomposition with
coefficients in {0, ±1/2, ±1, ±2}. It is exact over ℤ[1/2], and the Lean kernel checks it.

The second note, the reason for this email, proves R_ℝ(T_O) ≤ 24 (<Zenodo DOI>, PDF:
<link to paper.pdf>):

- **The decomposition.** It is invariant under a subgroup S3 = ⟨P3, P2⟩ of G2 made of signed
  permutations. It has three pairs of terms in the quaternion subalgebra Fix(P3) and three
  S3-orbits of six terms. With the conventions of your paper, the 512 Brent equations reduce
  to 88 equations in 88 unknowns.
- **The certificate.** A Krawczyk certificate has a dyadic centre, a dyadic approximate inverse
  and radius 2^-22. It gives K = κ + ω ≈ 0.035 and η ≈ 7.4·10^-9, a margin of about 31.
- **The Lean part.** The split between Lean and paper is the reverse of yours. The Lean kernel
  proves the reduction from 512 to 88 equations over every commutative ring. It also evaluates
  κ, ω and η exactly and checks both inequalities, in core Lean 4 without Mathlib and without
  native_decide. Krawczyk's theorem itself is proved only on paper. Your Mathlib formalization
  of the existence theorem is exactly the missing half, and I mention this in the paper.
- **Independent checks.** A separately written exact checker repeats everything. The generator
  reproduces the certificate byte for byte.
- **Other results.** The ansatz has no solution unless 2 is a unit, which has a one-line Lean
  proof. PSLQ at 600 digits finds no minimal polynomial of degree ≤ 12 for any coordinate.
  Numerically, the solution lies on a family of rank-24 decompositions of dimension 82. Of
  these, 48 directions are rescalings and 28 come from the triality algebra (orthogonal
  autotopies, Spin(8)). The remaining 6 are moduli: 5 within the S3-symmetric family and 1
  P3-invariant deformation that breaks P2.

I have two questions:

1. Do you see any problem with the argument or the certificate? I would value your view in
   particular since you have worked through the same Krawczyk set-up for rank 25.
2. I would like to post the note on arXiv (math.RA, cross-listed to cs.CC). As an independent
   researcher I need an endorsement. If you are willing to endorse me after reading the note,
   my arXiv endorsement code is <code>.

The code, the data and the Lean files are at
https://github.com/hipotures/conjectures/tree/main/results/octonion-multiplication-rank-24.

With best regards,
Andrzej Marszałek
Independent Researcher, ORCID 0009-0006-6148-2965
