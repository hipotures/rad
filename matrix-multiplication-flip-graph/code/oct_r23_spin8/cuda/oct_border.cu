// Batched RTX 4090 CUDA Levenberg-Marquardt Solver for Exact Bounded-Coefficient
// Degree-1 Real Border-Rank Laurent Systems:
//   F^(0)(x0)            = sum_{k=0}^{s-1} u0_k (x) v0_k (x) w0_k = 0
//   F^(1)(x0, x1, xreg)  = sum_{k=0}^{s-1} (u1_k v0_k w0_k + u0_k v1_k w0_k + u0_k v0_k w1_k)
//                        + sum_{k=0}^{r-1} ur_k (x) vr_k (x) wr_k - T_O = 0
//
// Linked into Rust via build.rs as part of liboctgpu.a.

#include <cuda_runtime.h>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <algorithm>
#include <vector>

#define CUDA_CHECK_B(call) do { \
    cudaError_t err = (call); \
    if (err != cudaSuccess) { \
        fprintf(stderr, "CUDA border error at %s:%d: %s\n", __FILE__, __LINE__, cudaGetErrorString(err)); \
        return -1; \
    } \
} while (0)

constexpr int B_BLOCK = 128;
constexpr int B_MAX_S = 32;
constexpr int B_MAX_R = 32;

struct BorderEqEntry {
    int32_t a, b, c;
    float rhs;
    float weight;
};

struct BorderSpec {
    int s_terms;
    int r_terms;
    int n_vars0;   // vars for x0 (and x1 has the same count n_vars0)
    int n_vars_r;  // vars for x_reg
    int n_vars;    // 2 * n_vars0 + n_vars_r
    int n_eqs;     // active equations per power of eps (total eqs = 2 * n_eqs)
    BorderEqEntry* eqs;
    int* s_row_ptr;
    int* s_col_var;
    float* s_col_coef;
    int* r_row_ptr;
    int* r_col_var;
    float* r_col_coef;
};

__device__ __forceinline__ uint64_t b_splitmix64(uint64_t& state) {
    state += 0x9e3779b97f4a7c15ULL;
    uint64_t z = state;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

__device__ __forceinline__ double b_rng_uniform(uint64_t& state) {
    return (double)(b_splitmix64(state) >> 11) * (1.0 / (double)(1ULL << 53));
}

__device__ __forceinline__ double b_rng_normal(uint64_t& state) {
    double u1 = b_rng_uniform(state);
    if (u1 < 1e-15) u1 = 1e-15;
    double u2 = b_rng_uniform(state);
    return sqrt(-2.0 * log(u1)) * cos(6.28318530717958647692 * u2);
}

template <typename T>
__device__ void b_eval_csr(
    int n_terms,
    const int* __restrict__ row_ptr,
    const int* __restrict__ col_var,
    const float* __restrict__ col_coef,
    const T* __restrict__ x,
    T* __restrict__ fac,
    int tid
) {
    int total = n_terms * 24;
    for (int s = tid; s < total; s += B_BLOCK) {
        int beg = row_ptr[s];
        int end = row_ptr[s + 1];
        T acc = (T)0;
        for (int p = beg; p < end; ++p) {
            acc += (T)col_coef[p] * x[col_var[p]];
        }
        fac[s] = acc;
    }
    __syncthreads();
}

template <typename T>
__device__ T b_compute_obj(
    const BorderSpec& spec,
    const T* __restrict__ fac0,
    const T* __restrict__ fac1,
    const T* __restrict__ facr,
    const T* __restrict__ x,
    T reg_l2,
    int tid,
    T* s_red
) {
    T local = (T)0;
    for (int ei = tid; ei < spec.n_eqs; ei += B_BLOCK) {
        BorderEqEntry eq = spec.eqs[ei];
        int a = eq.a, b = eq.b, c = eq.c;
        T sum0 = (T)0;
        T sum1 = -(T)eq.rhs;
        for (int k = 0; k < spec.s_terms; ++k) {
            int base = k * 24;
            T u0 = fac0[base + a];
            T v0 = fac0[base + 8 + b];
            T w0 = fac0[base + 16 + c];
            T u1 = fac1[base + a];
            T v1 = fac1[base + 8 + b];
            T w1 = fac1[base + 16 + c];
            sum0 += u0 * v0 * w0;
            sum1 += u1 * v0 * w0 + u0 * v1 * w0 + u0 * v0 * w1;
        }
        for (int k = 0; k < spec.r_terms; ++k) {
            int base = k * 24;
            sum1 += facr[base + a] * facr[base + 8 + b] * facr[base + 16 + c];
        }
        T w = (T)eq.weight;
        T r0 = ((T)8.0) * w * sum0;
        T r1 = w * sum1;
        local += r0 * r0 + r1 * r1;
    }
    if (reg_l2 > (T)0) {
        for (int v = tid; v < spec.n_vars; v += B_BLOCK) {
            local += reg_l2 * x[v] * x[v];
        }
    }
    s_red[tid] = local;
    __syncthreads();
    for (int s = B_BLOCK / 2; s > 0; s >>= 1) {
        if (tid < s) s_red[tid] += s_red[tid + s];
        __syncthreads();
    }
    T ans = s_red[0];
    __syncthreads();
    return ans;
}

template <typename T>
__device__ void b_build_normal_eqs(
    const BorderSpec& spec,
    const T* __restrict__ fac0,
    const T* __restrict__ fac1,
    const T* __restrict__ facr,
    const T* __restrict__ x,
    T reg_l2,
    T* __restrict__ J, // (2 * n_eqs) x n_vars
    T* __restrict__ r, // 2 * n_eqs
    T* __restrict__ H, // n_vars x n_vars
    T* __restrict__ g, // n_vars
    int tid
) {
    int N = spec.n_vars;
    int N0 = spec.n_vars0;
    int M = spec.n_eqs;
    int M2 = 2 * M;

    // Zero J
    int total_j = M2 * N;
    for (int idx = tid; idx < total_j; idx += B_BLOCK) {
        J[idx] = (T)0;
    }
    __syncthreads();

    // Fill rows ei (F^0) and M + ei (F^1)
    for (int ei = tid; ei < M; ei += B_BLOCK) {
        BorderEqEntry eq = spec.eqs[ei];
        int a = eq.a, b = eq.b, c = eq.c;
        T w = (T)eq.weight;
        T* row0 = J + ei * N;
        T* row1 = J + (M + ei) * N;

        T sum0 = (T)0;
        T sum1 = -(T)eq.rhs;
        for (int k = 0; k < spec.s_terms; ++k) {
            int base = k * 24;
            T u0 = fac0[base + a];
            T v0 = fac0[base + 8 + b];
            T w0 = fac0[base + 16 + c];
            T u1 = fac1[base + a];
            T v1 = fac1[base + 8 + b];
            T w1 = fac1[base + 16 + c];
            sum0 += u0 * v0 * w0;
            sum1 += u1 * v0 * w0 + u0 * v1 * w0 + u0 * v0 * w1;

            T w0_scale = ((T)8.0) * w;
            T d0_u = w * v0 * w0;
            T d0_v = w * u0 * w0;
            T d0_w = w * u0 * v0;

            T d1_u0 = w * (v1 * w0 + v0 * w1);
            T d1_v0 = w * (u1 * w0 + u0 * w1);
            T d1_w0 = w * (u1 * v0 + u0 * v1);

            // slot a
            for (int p = spec.s_row_ptr[base + a]; p < spec.s_row_ptr[base + a + 1]; ++p) {
                int v = spec.s_col_var[p];
                T coef = (T)spec.s_col_coef[p];
                row0[v] += coef * w0_scale * v0 * w0;
                row1[v] += coef * d1_u0;
                row1[N0 + v] += coef * d0_u;
            }
            // slot 8 + b
            for (int p = spec.s_row_ptr[base + 8 + b]; p < spec.s_row_ptr[base + 8 + b + 1]; ++p) {
                int v = spec.s_col_var[p];
                T coef = (T)spec.s_col_coef[p];
                row0[v] += coef * w0_scale * u0 * w0;
                row1[v] += coef * d1_v0;
                row1[N0 + v] += coef * d0_v;
            }
            // slot 16 + c
            for (int p = spec.s_row_ptr[base + 16 + c]; p < spec.s_row_ptr[base + 16 + c + 1]; ++p) {
                int v = spec.s_col_var[p];
                T coef = (T)spec.s_col_coef[p];
                row0[v] += coef * w0_scale * u0 * v0;
                row1[v] += coef * d1_w0;
                row1[N0 + v] += coef * d0_w;
            }
        }
        int reg_off = 2 * N0;
        for (int k = 0; k < spec.r_terms; ++k) {
            int base = k * 24;
            T ur = facr[base + a];
            T vr = facr[base + 8 + b];
            T wr = facr[base + 16 + c];
            sum1 += ur * vr * wr;

            T du = w * vr * wr;
            T dv = w * ur * wr;
            T dw = w * ur * vr;
            for (int p = spec.r_row_ptr[base + a]; p < spec.r_row_ptr[base + a + 1]; ++p) {
                row1[reg_off + spec.r_col_var[p]] += (T)spec.r_col_coef[p] * du;
            }
            for (int p = spec.r_row_ptr[base + 8 + b]; p < spec.r_row_ptr[base + 8 + b + 1]; ++p) {
                row1[reg_off + spec.r_col_var[p]] += (T)spec.r_col_coef[p] * dv;
            }
            for (int p = spec.r_row_ptr[base + 16 + c]; p < spec.r_row_ptr[base + 16 + c + 1]; ++p) {
                row1[reg_off + spec.r_col_var[p]] += (T)spec.r_col_coef[p] * dw;
            }
        }
        r[ei] = ((T)8.0) * w * sum0;
        r[M + ei] = w * sum1;
    }
    __syncthreads();

    // g = J^T r + reg_l2 * x
    for (int i = tid; i < N; i += B_BLOCK) {
        T acc = (reg_l2 > (T)0) ? (reg_l2 * x[i]) : (T)0;
        for (int ei = 0; ei < M2; ++ei) {
            acc += J[ei * N + i] * r[ei];
        }
        g[i] = acc;
    }

    // H = J^T J + reg_l2 * I (lower triangle)
    int n_tri = (N * (N + 1)) / 2;
    for (int idx = tid; idx < n_tri; idx += B_BLOCK) {
        int i = (int)((sqrt((double)(8.0 * idx + 1.0)) - 1.0) * 0.5);
        while ((i + 1) * (i + 2) / 2 <= idx) ++i;
        while (i * (i + 1) / 2 > idx) --i;
        int j = idx - i * (i + 1) / 2;
        T acc = (T)0;
        for (int ei = 0; ei < M2; ++ei) {
            acc += J[ei * N + i] * J[ei * N + j];
        }
        if (i == j && reg_l2 > (T)0) acc += reg_l2;
        H[i * N + j] = acc;
        H[j * N + i] = acc;
    }
    __syncthreads();
}

template <typename T>
__device__ bool b_parallel_cholesky(T* H, T* L, int N, T lambda, int tid, int* s_ok) {
    for (int idx = tid; idx < N * N; idx += B_BLOCK) L[idx] = H[idx];
    __syncthreads();
    for (int i = tid; i < N; i += B_BLOCK) {
        T diag = L[i * N + i];
        T damp = lambda * (diag > (T)1e-4 ? diag : (T)1e-4) + lambda * (T)1e-6;
        L[i * N + i] = diag + damp;
    }
    if (tid == 0) *s_ok = 1;
    __syncthreads();

    for (int j = 0; j < N; ++j) {
        if (tid == 0) {
            T d = L[j * N + j];
            if (!(d > (T)1e-24)) {
                *s_ok = 0;
            } else {
                L[j * N + j] = sqrt(d);
            }
        }
        __syncthreads();
        if (*s_ok == 0) return false;
        T ljj = L[j * N + j];
        T inv_ljj = (T)1 / ljj;
        for (int i = j + 1 + tid; i < N; i += B_BLOCK) {
            L[i * N + j] *= inv_ljj;
        }
        __syncthreads();
        int rem = N - 1 - j;
        int n_upd = (rem * (rem + 1)) / 2;
        for (int idx = tid; idx < n_upd; idx += B_BLOCK) {
            int ii = (int)((sqrt((double)(8.0 * idx + 1.0)) - 1.0) * 0.5);
            while ((ii + 1) * (ii + 2) / 2 <= idx) ++ii;
            while (ii * (ii + 1) / 2 > idx) --ii;
            int kk = idx - ii * (ii + 1) / 2;
            int row = j + 1 + ii;
            int col = j + 1 + kk;
            L[row * N + col] -= L[row * N + j] * L[col * N + j];
        }
        __syncthreads();
    }
    return true;
}

template <typename T>
__device__ void b_cholesky_solve_serial(const T* L, const T* g, T* dx, int N, int tid) {
    if (tid == 0) {
        for (int i = 0; i < N; ++i) {
            T s = -g[i];
            for (int j = 0; j < i; ++j) s -= L[i * N + j] * dx[j];
            dx[i] = s / L[i * N + i];
        }
        for (int i = N - 1; i >= 0; --i) {
            T s = dx[i];
            for (int j = i + 1; j < N; ++j) s -= L[j * N + i] * dx[j];
            dx[i] = s / L[i * N + i];
        }
    }
    __syncthreads();
}

template <typename T>
__global__ void border_lm_kernel(
    BorderSpec spec,
    int n_starts,
    int n_iters,
    T box_bound,
    T reg_l2,
    T init_scale,
    uint64_t seed_base,
    bool init_from_x,
    T* all_x,
    T* all_J,
    T* all_r,
    T* all_H,
    T* all_L,
    T* all_g,
    T* all_dx,
    T* all_xtry,
    double* out_res_l2
) {
    int bid = blockIdx.x;
    if (bid >= n_starts) return;
    int tid = threadIdx.x;
    int N = spec.n_vars;
    int M2 = 2 * spec.n_eqs;

    T* x = all_x + (size_t)bid * N;
    T* J = all_J + (size_t)bid * M2 * N;
    T* r = all_r + (size_t)bid * M2;
    T* H = all_H + (size_t)bid * N * N;
    T* L = all_L + (size_t)bid * N * N;
    T* g = all_g + (size_t)bid * N;
    T* dx = all_dx + (size_t)bid * N;
    T* xtry = all_xtry + (size_t)bid * N;

    __shared__ T s_fac0[B_MAX_S * 24];
    __shared__ T s_fac1[B_MAX_S * 24];
    __shared__ T s_facr[B_MAX_R * 24];
    __shared__ T s_red[B_BLOCK];
    __shared__ int s_ok;

    if (!init_from_x) {
        double sc = (bid & 1) ? ((double)init_scale * 1.45) : (double)init_scale;
        for (int i = tid; i < N; i += B_BLOCK) {
            uint64_t st = seed_base ^ ((uint64_t)bid * 0x9e3779b97f4a7c15ULL) ^ ((uint64_t)i * 0xbf58476d1ce4e5b9ULL);
            double v = b_rng_normal(st) * sc;
            if (v > (double)box_bound * 0.5) v = (double)box_bound * 0.5;
            if (v < -(double)box_bound * 0.5) v = -(double)box_bound * 0.5;
            x[i] = (T)v;
        }
        __syncthreads();
    }

    b_eval_csr(spec.s_terms, spec.s_row_ptr, spec.s_col_var, spec.s_col_coef, x, s_fac0, tid);
    b_eval_csr(spec.s_terms, spec.s_row_ptr, spec.s_col_var, spec.s_col_coef, x + spec.n_vars0, s_fac1, tid);
    if (spec.r_terms > 0) {
        b_eval_csr(spec.r_terms, spec.r_row_ptr, spec.r_col_var, spec.r_col_coef, x + 2 * spec.n_vars0, s_facr, tid);
    }
    T cur_obj = b_compute_obj(spec, s_fac0, s_fac1, s_facr, x, reg_l2, tid, s_red);
    T lambda = (T)1e-1;

    for (int it = 0; it < n_iters; ++it) {
        if (cur_obj < (T)1e-29) break;
        b_build_normal_eqs(spec, s_fac0, s_fac1, s_facr, x, reg_l2, J, r, H, g, tid);

        bool accepted = false;
        for (int tries = 0; tries < 6; ++tries) {
            if (b_parallel_cholesky(H, L, N, lambda, tid, &s_ok)) {
                b_cholesky_solve_serial(L, g, dx, N, tid);
                if (tid == 0) s_ok = 1;
                __syncthreads();
                for (int i = tid; i < N; i += B_BLOCK) {
                    T v = x[i] + dx[i];
                    if (!isfinite((double)v) || fabs((double)v) > (double)box_bound) {
                        atomicExch(&s_ok, 0);
                    }
                    xtry[i] = v;
                }
                __syncthreads();
                if (s_ok != 0) {
                    b_eval_csr(spec.s_terms, spec.s_row_ptr, spec.s_col_var, spec.s_col_coef, xtry, s_fac0, tid);
                    b_eval_csr(spec.s_terms, spec.s_row_ptr, spec.s_col_var, spec.s_col_coef, xtry + spec.n_vars0, s_fac1, tid);
                    if (spec.r_terms > 0) {
                        b_eval_csr(spec.r_terms, spec.r_row_ptr, spec.r_col_var, spec.r_col_coef, xtry + 2 * spec.n_vars0, s_facr, tid);
                    }
                    T new_obj = b_compute_obj(spec, s_fac0, s_fac1, s_facr, xtry, reg_l2, tid, s_red);
                    if (new_obj < cur_obj) {
                        for (int i = tid; i < N; i += B_BLOCK) x[i] = xtry[i];
                        __syncthreads();
                        cur_obj = new_obj;
                        lambda = (lambda * (T)0.35 > (T)1e-12) ? (lambda * (T)0.35) : (T)1e-12;
                        accepted = true;
                        break;
                    }
                }
            }
            lambda = (lambda * (T)5.0 < (T)1e8) ? (lambda * (T)5.0) : (T)1e8;
        }
        if (!accepted) {
            b_eval_csr(spec.s_terms, spec.s_row_ptr, spec.s_col_var, spec.s_col_coef, x, s_fac0, tid);
            b_eval_csr(spec.s_terms, spec.s_row_ptr, spec.s_col_var, spec.s_col_coef, x + spec.n_vars0, s_fac1, tid);
            if (spec.r_terms > 0) {
                b_eval_csr(spec.r_terms, spec.r_row_ptr, spec.r_col_var, spec.r_col_coef, x + 2 * spec.n_vars0, s_facr, tid);
            }
            if (lambda >= (T)1e7) break;
        }
    }

    if (tid == 0) {
        T pure = b_compute_obj(spec, s_fac0, s_fac1, s_facr, x, (T)0, 0, s_red);
        out_res_l2[bid] = sqrt((double)pure);
    }
}

extern "C" int oct_gpu_border_d1_batch(
    int32_t s_terms,
    int32_t r_terms,
    int32_t n_vars0,
    int32_t n_vars_r,
    int32_t n_eqs,
    int32_t s_nnz,
    int32_t r_nnz,
    const BorderEqEntry* h_eqs,
    const int32_t* h_s_row_ptr,
    const int32_t* h_s_col_var,
    const float* h_s_col_coef,
    const int32_t* h_r_row_ptr,
    const int32_t* h_r_col_var,
    const float* h_r_col_coef,
    int32_t n_starts,
    int32_t s1_iters,
    int32_t s2_topk,
    int32_t s2_iters,
    double box_bound,
    double reg_l2,
    double init_scale,
    uint64_t seed_base,
    double* out_x,
    double* out_res_l2,
    double* out_time_s
) {
    cudaEvent_t ev0, ev1;
    CUDA_CHECK_B(cudaEventCreate(&ev0));
    CUDA_CHECK_B(cudaEventCreate(&ev1));
    CUDA_CHECK_B(cudaEventRecord(ev0));

    int N = 2 * n_vars0 + n_vars_r;
    int M2 = 2 * n_eqs;

    BorderSpec spec{};
    spec.s_terms = s_terms;
    spec.r_terms = r_terms;
    spec.n_vars0 = n_vars0;
    spec.n_vars_r = n_vars_r;
    spec.n_vars = N;
    spec.n_eqs = n_eqs;

    CUDA_CHECK_B(cudaMalloc(&spec.eqs, n_eqs * sizeof(BorderEqEntry)));
    CUDA_CHECK_B(cudaMemcpy(spec.eqs, h_eqs, n_eqs * sizeof(BorderEqEntry), cudaMemcpyHostToDevice));
    CUDA_CHECK_B(cudaMalloc(&spec.s_row_ptr, (s_terms * 24 + 1) * sizeof(int)));
    CUDA_CHECK_B(cudaMemcpy(spec.s_row_ptr, h_s_row_ptr, (s_terms * 24 + 1) * sizeof(int), cudaMemcpyHostToDevice));
    CUDA_CHECK_B(cudaMalloc(&spec.s_col_var, std::max(1, s_nnz) * sizeof(int)));
    CUDA_CHECK_B(cudaMalloc(&spec.s_col_coef, std::max(1, s_nnz) * sizeof(float)));
    if (s_nnz > 0) {
        CUDA_CHECK_B(cudaMemcpy(spec.s_col_var, h_s_col_var, s_nnz * sizeof(int), cudaMemcpyHostToDevice));
        CUDA_CHECK_B(cudaMemcpy(spec.s_col_coef, h_s_col_coef, s_nnz * sizeof(float), cudaMemcpyHostToDevice));
    }
    CUDA_CHECK_B(cudaMalloc(&spec.r_row_ptr, (r_terms * 24 + 1) * sizeof(int)));
    CUDA_CHECK_B(cudaMemcpy(spec.r_row_ptr, h_r_row_ptr, (r_terms * 24 + 1) * sizeof(int), cudaMemcpyHostToDevice));
    CUDA_CHECK_B(cudaMalloc(&spec.r_col_var, std::max(1, r_nnz) * sizeof(int)));
    CUDA_CHECK_B(cudaMalloc(&spec.r_col_coef, std::max(1, r_nnz) * sizeof(float)));
    if (r_nnz > 0) {
        CUDA_CHECK_B(cudaMemcpy(spec.r_col_var, h_r_col_var, r_nnz * sizeof(int), cudaMemcpyHostToDevice));
        CUDA_CHECK_B(cudaMemcpy(spec.r_col_coef, h_r_col_coef, r_nnz * sizeof(float), cudaMemcpyHostToDevice));
    }

    // Stage 1 (FP32) chunked to stay well inside 24 GB VRAM
    int max_chunk = std::min(n_starts, 2048);
    size_t per_start_f32 = (size_t)(M2 * N + 2 * N * N + 4 * N + M2) * sizeof(float);
    while (max_chunk > 128 && (size_t)max_chunk * per_start_f32 > (size_t)12ULL * 1024 * 1024 * 1024) {
        max_chunk /= 2;
    }

    float *d_x, *d_J, *d_r, *d_H, *d_L, *d_g, *d_dx, *d_xtry;
    double *d_res;
    CUDA_CHECK_B(cudaMalloc(&d_x, (size_t)max_chunk * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_J, (size_t)max_chunk * M2 * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_r, (size_t)max_chunk * M2 * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_H, (size_t)max_chunk * N * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_L, (size_t)max_chunk * N * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_g, (size_t)max_chunk * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_dx, (size_t)max_chunk * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_xtry, (size_t)max_chunk * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_res, (size_t)max_chunk * sizeof(double)));

    std::vector<float> h_all_x((size_t)n_starts * N);
    std::vector<double> h_all_res(n_starts);

    for (int off = 0; off < n_starts; off += max_chunk) {
        int cur = std::min(max_chunk, n_starts - off);
        border_lm_kernel<float><<<cur, B_BLOCK>>>(
            spec, cur, s1_iters, (float)box_bound, (float)reg_l2, (float)init_scale,
            seed_base + (uint64_t)off * 1009ULL, false,
            d_x, d_J, d_r, d_H, d_L, d_g, d_dx, d_xtry, d_res
        );
        CUDA_CHECK_B(cudaGetLastError());
        CUDA_CHECK_B(cudaDeviceSynchronize());
        CUDA_CHECK_B(cudaMemcpy(h_all_x.data() + (size_t)off * N, d_x, (size_t)cur * N * sizeof(float), cudaMemcpyDeviceToHost));
        CUDA_CHECK_B(cudaMemcpy(h_all_res.data() + off, d_res, (size_t)cur * sizeof(double), cudaMemcpyDeviceToHost));
    }

    cudaFree(d_x); cudaFree(d_J); cudaFree(d_r); cudaFree(d_H);
    cudaFree(d_L); cudaFree(d_g); cudaFree(d_dx); cudaFree(d_xtry); cudaFree(d_res);

    // Select top-K for Stage 2 (FP64 unregularized polish)
    int K = std::min(n_starts, std::max(1, s2_topk));
    std::vector<int> order(n_starts);
    for (int i = 0; i < n_starts; ++i) order[i] = i;
    std::partial_sort(order.begin(), order.begin() + K, order.end(), [&](int a, int b) {
        double ra = std::isfinite(h_all_res[a]) ? h_all_res[a] : 1e30;
        double rb = std::isfinite(h_all_res[b]) ? h_all_res[b] : 1e30;
        return ra < rb;
    });

    std::vector<double> h_x64((size_t)K * N);
    for (int i = 0; i < K; ++i) {
        int src = order[i];
        for (int j = 0; j < N; ++j) h_x64[(size_t)i * N + j] = (double)h_all_x[(size_t)src * N + j];
    }

    double *d2_x, *d2_J, *d2_r, *d2_H, *d2_L, *d2_g, *d2_dx, *d2_xtry, *d2_res;
    CUDA_CHECK_B(cudaMalloc(&d2_x, (size_t)K * N * sizeof(double)));
    CUDA_CHECK_B(cudaMalloc(&d2_J, (size_t)K * M2 * N * sizeof(double)));
    CUDA_CHECK_B(cudaMalloc(&d2_r, (size_t)K * M2 * sizeof(double)));
    CUDA_CHECK_B(cudaMalloc(&d2_H, (size_t)K * N * N * sizeof(double)));
    CUDA_CHECK_B(cudaMalloc(&d2_L, (size_t)K * N * N * sizeof(double)));
    CUDA_CHECK_B(cudaMalloc(&d2_g, (size_t)K * N * sizeof(double)));
    CUDA_CHECK_B(cudaMalloc(&d2_dx, (size_t)K * N * sizeof(double)));
    CUDA_CHECK_B(cudaMalloc(&d2_xtry, (size_t)K * N * sizeof(double)));
    CUDA_CHECK_B(cudaMalloc(&d2_res, (size_t)K * sizeof(double)));
    CUDA_CHECK_B(cudaMemcpy(d2_x, h_x64.data(), (size_t)K * N * sizeof(double), cudaMemcpyHostToDevice));

    border_lm_kernel<double><<<K, B_BLOCK>>>(
        spec, K, s2_iters, box_bound, 0.0, init_scale, seed_base, true,
        d2_x, d2_J, d2_r, d2_H, d2_L, d2_g, d2_dx, d2_xtry, d2_res
    );
    CUDA_CHECK_B(cudaGetLastError());
    CUDA_CHECK_B(cudaDeviceSynchronize());

    CUDA_CHECK_B(cudaMemcpy(out_x, d2_x, (size_t)K * N * sizeof(double), cudaMemcpyDeviceToHost));
    CUDA_CHECK_B(cudaMemcpy(out_res_l2, d2_res, (size_t)K * sizeof(double), cudaMemcpyDeviceToHost));

    cudaFree(d2_x); cudaFree(d2_J); cudaFree(d2_r); cudaFree(d2_H);
    cudaFree(d2_L); cudaFree(d2_g); cudaFree(d2_dx); cudaFree(d2_xtry); cudaFree(d2_res);
    cudaFree(spec.eqs); cudaFree(spec.s_row_ptr); cudaFree(spec.s_col_var); cudaFree(spec.s_col_coef);
    cudaFree(spec.r_row_ptr); cudaFree(spec.r_col_var); cudaFree(spec.r_col_coef);

    CUDA_CHECK_B(cudaEventRecord(ev1));
    CUDA_CHECK_B(cudaEventSynchronize(ev1));
    float ms = 0.0f;
    cudaEventElapsedTime(&ms, ev0, ev1);
    *out_time_s = (double)ms * 1e-3;
    cudaEventDestroy(ev0);
    cudaEventDestroy(ev1);
    return 0;
}
