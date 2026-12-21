# Exact `1 + (n-1)` Border Block Records for `us`, `uw`, and `uk`

## Construction (`code/ux_border1_build.py`)

Using the block split with $p = 1, q = n - 1$:
$$\begin{bmatrix} U_{11} & U_{12} \\ 0 & U_{22} \end{bmatrix} \begin{bmatrix} B_{11} & B_{12} \\ B_{21} & B_{22} \end{bmatrix} = \begin{bmatrix} U_{11}B_{11} + U_{12}B_{21} & U_{11}B_{12} + U_{12}B_{22} \\ U_{22}B_{21} & U_{22}B_{22} \end{bmatrix}$$

with pure-$\mathbb{Z}_T$ matrix-vector products for $U_{12} B_{22}$ ($q(q+1)/2$ for `S/W`, $q(q+1)/2 - 1$ for `K` via $D_{q-1}$ elimination), direct $U_{22} B_{21}$ ($q(q+1)/2$), dot product $U_{12} B_{21}$ ($q$), scaling $U_{11} B_{12}$ ($q$), $U_{11} B_{11}$ ($1$, or $0$ for `uk`), and the verified `rank-catalog.json` subblock `(op, n-1)`.

## Verified World / `Z_T` Records (7 New Records, `−62` Ranks Total)

| Format | Previous Best | New Record | Gain | `nnz` | `fmm verify-struct` |
| --- | ---: | ---: | ---: | ---: | --- |
| **`us9`** | `299` (`Z_T`) | **`285`** (`Z_T`) | **−14** | `3187` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`uw9`** | `299` (`Z_T`) | **`285`** (`Z_T`) | **−14** | `3319` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`uk9`** | `276` (`Z`) | **`274`** (`Q`) | **−2** | `4737` | `mismatches=0 maxden=891` |
| **`uk9`** (`Z_T`) | `288` (`Z_T`) | **`277`** (`Z_T`) | **−11** | `3127` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`us10`** | `401` (`Z_T`) | **`394`** (`Z_T`) | **−7** | `3658` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`uw10`** | `401` (`Z_T`) | **`394`** (`Z_T`) | **−7** | `3790` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`uk10`** (`Z_T`) | `391` (`Z_T`) | **`384`** (`Z_T`) | **−7** | `3604` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
