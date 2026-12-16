// Batched RTX 4090 CUDA Levenberg-Marquardt Solver for Exact Bounded-Coefficient
// Degree 1–3 Real Border-Rank Laurent Systems:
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
    int degree;
    bool complex;
    bool soft_box;
    int s_terms;
    int r_terms;
    int n_vars0;   // vars for x0 (and x1 has the same count n_vars0)
    int n_vars_r;  // vars for x_reg
    int n_vars;    // (degree + 1) * n_vars0 + n_vars_r
    int n_eqs;     // active equations per power of eps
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
__device__ void b_add_derivative(
    T* row, int slot, T value, const int* ptr, const int* var, const float* coef
) {
    for (int p = ptr[slot]; p < ptr[slot + 1]; ++p) {
        row[var[p]] += (T)coef[p] * value;
    }
}

template <typename T, bool derivative>
__device__ T b_equation(
    const BorderSpec& spec, const T* singular, const T* regular, int equation, T* row
) {
    int power = equation / spec.n_eqs;
    BorderEqEntry eq = spec.eqs[equation % spec.n_eqs];
    int width = spec.s_terms * 24;
    if (spec.complex) {
        T weight = (T)eq.weight;
        T value = power == 0 ? -(T)eq.rhs : (T)0;
        int width = spec.s_terms * 24;
        for (int k = 0; k < spec.s_terms; ++k) {
            int a = k * 24 + eq.a, b = k * 24 + 8 + eq.b, c = k * 24 + 16 + eq.c;
            for (int i = 0; i <= 1; ++i) {
                for (int j = 0; j <= 1; ++j) {
                    int l = power ^ i ^ j;
                    T sign = i + j + l < 2 ? (T)1 : (T)-1;
                    T u = singular[i * width + a];
                    T v = singular[j * width + b];
                    T w = singular[l * width + c];
                    value += sign * u * v * w;
                    if constexpr (derivative) {
                        b_add_derivative(row + i * spec.n_vars0, a, sign * weight * v * w,
                                         spec.s_row_ptr, spec.s_col_var, spec.s_col_coef);
                        b_add_derivative(row + j * spec.n_vars0, b, sign * weight * u * w,
                                         spec.s_row_ptr, spec.s_col_var, spec.s_col_coef);
                        b_add_derivative(row + l * spec.n_vars0, c, sign * weight * u * v,
                                         spec.s_row_ptr, spec.s_col_var, spec.s_col_coef);
                    }
                }
            }
        }
        return weight * value;
    }
    T weight = (T)eq.weight * (power < spec.degree ? (T)8 : (T)1);
    T value = power == spec.degree ? -(T)eq.rhs : (T)0;
    for (int k = 0; k < spec.s_terms; ++k) {
        int base = k * 24;
        int a = base + eq.a, b = base + 8 + eq.b, c = base + 16 + eq.c;
        for (int i = 0; i <= power; ++i) {
            for (int j = 0; j <= power - i; ++j) {
                int l = power - i - j;
                T u = singular[i * width + a];
                T v = singular[j * width + b];
                T w = singular[l * width + c];
                value += u * v * w;
                if constexpr (derivative) {
                    b_add_derivative(row + i * spec.n_vars0, a, weight * v * w,
                                     spec.s_row_ptr, spec.s_col_var, spec.s_col_coef);
                    b_add_derivative(row + j * spec.n_vars0, b, weight * u * w,
                                     spec.s_row_ptr, spec.s_col_var, spec.s_col_coef);
                    b_add_derivative(row + l * spec.n_vars0, c, weight * u * v,
                                     spec.s_row_ptr, spec.s_col_var, spec.s_col_coef);
                }
            }
        }
    }
    if (power == spec.degree) {
        for (int k = 0; k < spec.r_terms; ++k) {
            int base = k * 24;
            int a = base + eq.a, b = base + 8 + eq.b, c = base + 16 + eq.c;
            T u = regular[a], v = regular[b], w = regular[c];
            value += u * v * w;
            if constexpr (derivative) {
                T* regular_row = row + (spec.degree + 1) * spec.n_vars0;
                b_add_derivative(regular_row, a, weight * v * w,
                                 spec.r_row_ptr, spec.r_col_var, spec.r_col_coef);
                b_add_derivative(regular_row, b, weight * u * w,
                                 spec.r_row_ptr, spec.r_col_var, spec.r_col_coef);
                b_add_derivative(regular_row, c, weight * u * v,
                                 spec.r_row_ptr, spec.r_col_var, spec.r_col_coef);
            }
        }
    }
    return weight * value;
}

template <typename T>
__device__ T b_compute_obj(
    const BorderSpec& spec, const T* singular, const T* regular,
    const T* x, T reg_l2, int tid, T* reduction
) {
    T local = 0;
    for (int i = tid; i < (spec.degree + 1) * spec.n_eqs; i += B_BLOCK) {
        T value = b_equation<T, false>(spec, singular, regular, i, nullptr);
        local += value * value;
    }
    if (reg_l2 > (T)0) {
        for (int i = tid; i < spec.n_vars; i += B_BLOCK) local += reg_l2 * x[i] * x[i];
    }
    if (spec.soft_box) {
        for (int i = tid; i < spec.n_vars; i += B_BLOCK) {
            T excess = fmax((T)0, fabs(x[i]) - (T)5.75);
            local += (T)0.001 * excess * excess;
        }
    }
    reduction[tid] = local;
    __syncthreads();
    for (int stride = B_BLOCK / 2; stride > 0; stride >>= 1) {
        if (tid < stride) reduction[tid] += reduction[tid + stride];
        __syncthreads();
    }
    T objective = reduction[0];
    __syncthreads();
    return objective;
}


template <typename T>
__device__ void b_fill_jacobian(
    const BorderSpec& spec, const T* singular, const T* regular,
    T* J, T* r, int tid
) {
    int width = spec.n_vars;
    int rows = (spec.degree + 1) * spec.n_eqs;
    for (int i = tid; i < width * rows; i += B_BLOCK) J[i] = (T)0;
    __syncthreads();
    for (int i = tid; i < rows; i += B_BLOCK) {
        r[i] = b_equation<T, true>(spec, singular, regular, i, J + i * width);
    }
    __syncthreads();
}

template <typename T>
__device__ void b_diagonal_direction(
    const BorderSpec& spec, const T* singular, const T* regular, const T* x,
    T reg_l2, T* J, T* r, T* direction, int tid
) {
    b_fill_jacobian(spec, singular, regular, J, r, tid);
    int width = spec.n_vars;
    int rows = (spec.degree + 1) * spec.n_eqs;
    for (int i = tid; i < width; i += B_BLOCK) {
        T g = reg_l2 * x[i], diag = reg_l2 + (T)1e-4;
        for (int k = 0; k < rows; ++k) {
            T v = J[k * width + i];
            g += v * r[k];
            diag += v * v;
        }
        if (spec.soft_box && fabs(x[i]) > (T)5.75) {
            g += (T)0.001 * (x[i] - copysign((T)5.75, x[i]));
            diag += (T)0.001;
        }
        direction[i] = -g / diag;
    }
    __syncthreads();
}

template <typename T>
__device__ void b_build_normal_eqs(
    const BorderSpec& spec, const T* singular, const T* regular, const T* x,
    T reg_l2, T* J, T* r, T* H, T* g, int tid
) {
    int N = spec.n_vars;
    int M2 = (spec.degree + 1) * spec.n_eqs;
    b_fill_jacobian(spec, singular, regular, J, r, tid);

    // g = J^T r + reg_l2 * x
    for (int i = tid; i < N; i += B_BLOCK) {
        T acc = (reg_l2 > (T)0) ? (reg_l2 * x[i]) : (T)0;
        for (int ei = 0; ei < M2; ++ei) {
            acc += J[ei * N + i] * r[ei];
        }
        if (spec.soft_box && fabs(x[i]) > (T)5.75) {
            acc += (T)0.001 * (x[i] - copysign((T)5.75, x[i]));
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
        if (i == j && spec.soft_box && fabs(x[i]) > (T)5.75) acc += (T)0.001;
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
__device__ void b_eval_all(const BorderSpec& spec, const T* x, T* singular, T* regular, int tid) {
    for (int i = 0; i <= spec.degree; ++i) {
        b_eval_csr(spec.s_terms, spec.s_row_ptr, spec.s_col_var, spec.s_col_coef,
                   x + i * spec.n_vars0, singular + i * spec.s_terms * 24, tid);
    }
    if (spec.r_terms > 0) {
        b_eval_csr(spec.r_terms, spec.r_row_ptr, spec.r_col_var, spec.r_col_coef,
                   x + (spec.degree + 1) * spec.n_vars0, regular, tid);
    }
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
    int M2 = (spec.degree + 1) * spec.n_eqs;

    T* x = all_x + (size_t)bid * N;
    T* J = all_J + (size_t)bid * M2 * N;
    T* r = all_r + (size_t)bid * M2;
    bool diagonal = all_H == nullptr;
    T* H = diagonal ? nullptr : all_H + (size_t)bid * N * N;
    T* L = diagonal ? nullptr : all_L + (size_t)bid * N * N;
    T* g = all_g + (size_t)bid * N;
    T* dx = all_dx + (size_t)bid * N;
    T* xtry = all_xtry + (size_t)bid * N;

    __shared__ T s_fac[4 * B_MAX_S * 24];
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

    b_eval_all(spec, x, s_fac, s_facr, tid);
    T cur_obj = b_compute_obj(spec, s_fac, s_facr, x, reg_l2, tid, s_red);
    T lambda = (T)1e-1;
    T step_scale = (T)0.15;

    for (int it = 0; it < n_iters; ++it) {
        if (cur_obj < (T)1e-29) break;

        if (diagonal) {
            b_diagonal_direction(spec, s_fac, s_facr, x, reg_l2, J, r, dx, tid);
            bool accepted = false;
            for (int retry = 0; retry < 10; ++retry) {
                for (int i = tid; i < N; i += B_BLOCK) {
                    xtry[i] = fmin(box_bound, fmax(-box_bound, x[i] + step_scale * dx[i]));
                }
                __syncthreads();
                b_eval_all(spec, xtry, s_fac, s_facr, tid);
                T obj = b_compute_obj(spec, s_fac, s_facr, xtry, reg_l2, tid, s_red);
                if (obj < cur_obj) {
                    for (int i = tid; i < N; i += B_BLOCK) x[i] = xtry[i];
                    __syncthreads();
                    cur_obj = obj;
                    step_scale = fmin((T)0.8, (T)1.3 * step_scale);
                    accepted = true;
                    break;
                }
                step_scale *= (T)0.5;
            }
            if (!accepted) {
                b_eval_all(spec, x, s_fac, s_facr, tid);
                break;
            }
            continue;
        }
        b_build_normal_eqs(spec, s_fac, s_facr, x, reg_l2, J, r, H, g, tid);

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
                    b_eval_all(spec, xtry, s_fac, s_facr, tid);
                    T new_obj = b_compute_obj(spec, s_fac, s_facr, xtry, reg_l2, tid, s_red);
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
            b_eval_all(spec, x, s_fac, s_facr, tid);
            if (lambda >= (T)1e7) break;
        }
    }

    spec.soft_box = false;
    T pure = b_compute_obj(spec, s_fac, s_facr, x, (T)0, tid, s_red);
    if (tid == 0) out_res_l2[bid] = sqrt((double)pure);
}

extern "C" int oct_gpu_border_batch(
    int32_t degree,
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
    const double* initial,
    double* out_x,
    double* out_res_l2,
    double* out_time_s
) {
    cudaEvent_t ev0, ev1;
    CUDA_CHECK_B(cudaEventCreate(&ev0));
    CUDA_CHECK_B(cudaEventCreate(&ev1));
    CUDA_CHECK_B(cudaEventRecord(ev0));

    bool complex = degree == -1;
    if (complex) degree = 1;
    int N = (degree + 1) * n_vars0 + n_vars_r;
    int M2 = (degree + 1) * n_eqs;

    BorderSpec spec{};
    spec.degree = degree;
    spec.complex = complex;
    spec.soft_box = !complex && degree > 1;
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
    bool diagonal = !initial && (complex || degree > 1) && N >= 250;
    int max_chunk = initial ? 1 : std::min(n_starts, 2048);
    size_t per_start_f32 = (size_t)(M2 * N + (diagonal ? 0 : 2 * N * N) + 4 * N + M2) * sizeof(float);
    while (max_chunk > 128 && (size_t)max_chunk * per_start_f32 > (size_t)12ULL * 1024 * 1024 * 1024) {
        max_chunk /= 2;
    }

    float *d_x, *d_J, *d_r, *d_H, *d_L, *d_g, *d_dx, *d_xtry;
    double *d_res;
    CUDA_CHECK_B(cudaMalloc(&d_x, (size_t)max_chunk * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_J, (size_t)max_chunk * M2 * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_r, (size_t)max_chunk * M2 * sizeof(float)));
    d_H = d_L = nullptr;
    if (!diagonal) {
        CUDA_CHECK_B(cudaMalloc(&d_H, (size_t)max_chunk * N * N * sizeof(float)));
        CUDA_CHECK_B(cudaMalloc(&d_L, (size_t)max_chunk * N * N * sizeof(float)));
    }
    CUDA_CHECK_B(cudaMalloc(&d_g, (size_t)max_chunk * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_dx, (size_t)max_chunk * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_xtry, (size_t)max_chunk * N * sizeof(float)));
    CUDA_CHECK_B(cudaMalloc(&d_res, (size_t)max_chunk * sizeof(double)));

    std::vector<float> h_all_x((size_t)n_starts * N);
    std::vector<double> h_all_res(n_starts);

    for (int off = 0; !initial && off < n_starts; off += max_chunk) {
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
    if (!initial) std::partial_sort(order.begin(), order.begin() + K, order.end(), [&](int a, int b) {
        double ra = std::isfinite(h_all_res[a]) ? h_all_res[a] : 1e30;
        double rb = std::isfinite(h_all_res[b]) ? h_all_res[b] : 1e30;
        return ra < rb;
    });

    std::vector<double> h_x64((size_t)K * N);
    if (initial) std::copy(initial, initial + (size_t)K * N, h_x64.begin());
    else for (int i = 0; i < K; ++i) {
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

extern "C" int oct_gpu_border_d1_batch(
    int s, int r, int n0, int nr, int m, int sn, int rn, const BorderEqEntry* eq,
    const int* sr, const int* sv, const float* sc, const int* rr, const int* rv, const float* rc,
    int starts, int coarse, int topk, int fine, double box, double reg, double scale,
    uint64_t seed, double* x, double* res, double* seconds
) {
    return oct_gpu_border_batch(1, s, r, n0, nr, m, sn, rn, eq, sr, sv, sc, rr, rv, rc,
                                starts, coarse, topk, fine, box, reg, scale, seed, nullptr, x, res, seconds);
}
