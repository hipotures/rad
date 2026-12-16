// Batched RTX 4090 CUDA Levenberg-Marquardt Solver for Spin(8)-Equivariant
// Octonion Tensor Decompositions (Stage 1 FP32 regularized warm-start +
// Stage 2 FP64 unregularized LM polish).
//
// Linked into Rust via build.rs as liboctgpu.a.

#include <cuda_runtime.h>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <algorithm>
#include <vector>

#define CUDA_CHECK(call) do { \
    cudaError_t err = (call); \
    if (err != cudaSuccess) { \
        fprintf(stderr, "CUDA error at %s:%d: %s\n", __FILE__, __LINE__, cudaGetErrorString(err)); \
        return -1; \
    } \
} while (0)

constexpr int BLOCK_SIZE = 128;
constexpr int MAX_RANK = 64;

struct EqEntry {
    int32_t a, b, c;
    float rhs;
    float weight; // sqrt(orbit_size) for exact full-512 L2
};

struct DeviceSpec {
    int rank;
    int n_vars;
    int n_eqs;
    int total_nnz;
    EqEntry* eqs;
    int* row_ptr;
    int* col_var;
    float* col_coef;
};

__device__ __forceinline__ uint64_t splitmix64(uint64_t& state) {
    state += 0x9e3779b97f4a7c15ULL;
    uint64_t z = state;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

__device__ __forceinline__ double rng_uniform(uint64_t& state) {
    return (double)(splitmix64(state) >> 11) * (1.0 / (double)(1ULL << 53));
}

__device__ __forceinline__ double rng_normal(uint64_t& state) {
    double u1 = rng_uniform(state);
    if (u1 < 1e-15) u1 = 1e-15;
    double u2 = rng_uniform(state);
    return sqrt(-2.0 * log(u1)) * cos(6.28318530717958647692 * u2);
}

template <typename T>
__device__ void eval_factors(
    const DeviceSpec& spec,
    const T* __restrict__ x,
    T* __restrict__ fac,
    int tid
) {
    int total_slots = spec.rank * 24;
    for (int s = tid; s < total_slots; s += BLOCK_SIZE) {
        int beg = spec.row_ptr[s];
        int end = spec.row_ptr[s + 1];
        T acc = (T)0;
        for (int p = beg; p < end; ++p) {
            acc += (T)spec.col_coef[p] * x[spec.col_var[p]];
        }
        fac[s] = acc;
    }
    __syncthreads();
}

template <typename T>
__device__ T compute_res_l2_sq(
    const DeviceSpec& spec,
    const T* __restrict__ fac,
    T* __restrict__ f_buf,
    T* __restrict__ s_red,
    int tid
) {
    T local_ss = (T)0;
    int R = spec.rank;
    for (int e = tid; e < spec.n_eqs; e += BLOCK_SIZE) {
        EqEntry eq = spec.eqs[e];
        T val = -(T)eq.rhs;
        for (int r = 0; r < R; ++r) {
            T ua = fac[(r * 3 + 0) * 8 + eq.a];
            T vb = fac[(r * 3 + 1) * 8 + eq.b];
            T wc = fac[(r * 3 + 2) * 8 + eq.c];
            val += ua * vb * wc;
        }
        T wval = val * (T)eq.weight;
        f_buf[e] = wval;
        local_ss += wval * wval;
    }
    s_red[tid] = local_ss;
    __syncthreads();
    for (int stride = BLOCK_SIZE / 2; stride > 0; stride >>= 1) {
        if (tid < stride) s_red[tid] += s_red[tid + stride];
        __syncthreads();
    }
    T res = s_red[0];
    __syncthreads();
    return res;
}

template <typename T>
__device__ void compute_res_and_jac(
    const DeviceSpec& spec,
    const T* __restrict__ fac,
    T* __restrict__ f_buf,
    T* __restrict__ J_buf,
    int tid
) {
    int R = spec.rank;
    int N = spec.n_vars;
    for (int e = tid; e < spec.n_eqs; e += BLOCK_SIZE) {
        EqEntry eq = spec.eqs[e];
        T* jrow = J_buf + (size_t)e * N;
        for (int v = 0; v < N; ++v) jrow[v] = (T)0;
        T val = -(T)eq.rhs;
        T w = (T)eq.weight;
        for (int r = 0; r < R; ++r) {
            int su = (r * 3 + 0) * 8 + eq.a;
            int sv = (r * 3 + 1) * 8 + eq.b;
            int sw = (r * 3 + 2) * 8 + eq.c;
            T ua = fac[su];
            T vb = fac[sv];
            T wc = fac[sw];
            val += ua * vb * wc;

            T vw = vb * wc * w;
            T uw = ua * wc * w;
            T uv = ua * vb * w;

            for (int p = spec.row_ptr[su]; p < spec.row_ptr[su + 1]; ++p)
                jrow[spec.col_var[p]] += (T)spec.col_coef[p] * vw;
            for (int p = spec.row_ptr[sv]; p < spec.row_ptr[sv + 1]; ++p)
                jrow[spec.col_var[p]] += (T)spec.col_coef[p] * uw;
            for (int p = spec.row_ptr[sw]; p < spec.row_ptr[sw + 1]; ++p)
                jrow[spec.col_var[p]] += (T)spec.col_coef[p] * uv;
        }
        f_buf[e] = val * w;
    }
    __syncthreads();
}

template <typename T>
__device__ int parallel_cholesky(T* __restrict__ H, int N, int* __restrict__ s_ok, int tid) {
    if (tid == 0) *s_ok = 1;
    __syncthreads();

    for (int k = 0; k < N; ++k) {
        if (tid == 0) {
            T diag = H[(size_t)k * N + k];
            if (!(diag > (T)1e-30)) {
                *s_ok = 0;
            } else {
                H[(size_t)k * N + k] = sqrt(diag);
            }
        }
        __syncthreads();
        if (*s_ok == 0) return 0;

        T lkk = H[(size_t)k * N + k];
        T inv_lkk = (T)1 / lkk;
        for (int i = k + 1 + tid; i < N; i += BLOCK_SIZE) {
            H[(size_t)i * N + k] *= inv_lkk;
        }
        __syncthreads();

        int rem = N - (k + 1);
        int total_pairs = rem * (rem + 1) / 2;
        for (int idx = tid; idx < total_pairs; idx += BLOCK_SIZE) {
            int ri = (int)((sqrtf((float)(8 * idx + 1)) - 1.0f) * 0.5f);
            while ((ri + 1) * (ri + 2) / 2 <= idx) ++ri;
            while (ri * (ri + 1) / 2 > idx) --ri;
            int rj = idx - ri * (ri + 1) / 2;
            int i = k + 1 + ri;
            int j = k + 1 + rj;
            H[(size_t)i * N + j] -= H[(size_t)i * N + k] * H[(size_t)j * N + k];
        }
        __syncthreads();
    }
    return 1;
}

template <typename T>
__device__ void cholesky_solve(
    const T* __restrict__ L,
    const T* __restrict__ b,
    T* __restrict__ y,
    int N,
    int tid
) {
    if (tid == 0) {
        for (int i = 0; i < N; ++i) {
            T s = b[i];
            for (int k = 0; k < i; ++k) s -= L[(size_t)i * N + k] * y[k];
            y[i] = s / L[(size_t)i * N + i];
        }
        for (int i = N - 1; i >= 0; --i) {
            T s = y[i];
            for (int k = i + 1; k < N; ++k) s -= L[(size_t)k * N + i] * y[k];
            y[i] = s / L[(size_t)i * N + i];
        }
    }
    __syncthreads();
}

template <typename T>
__global__ void lm_batch_kernel(
    DeviceSpec spec,
    T* __restrict__ d_x,
    T* __restrict__ d_work_J,
    T* __restrict__ d_work_H,
    T* __restrict__ d_work_vec,
    double* __restrict__ d_res_l2,
    double* __restrict__ d_max_norm,
    int n_starts,
    int max_iters,
    double box,
    double reg_l2,
    double init_scale,
    uint64_t seed_base,
    int do_init,
    double stop_tol
) {
    int bid = blockIdx.x;
    if (bid >= n_starts) return;
    int tid = threadIdx.x;

    int N = spec.n_vars;
    int M = spec.n_eqs;

    __shared__ T s_fac[MAX_RANK * 24];
    __shared__ T s_red[BLOCK_SIZE];
    __shared__ int s_ok;

    T* x = d_x + (size_t)bid * N;
    T* J = d_work_J + (size_t)bid * M * N;
    T* H = d_work_H + (size_t)bid * N * N;
    T* vec_base = d_work_vec + (size_t)bid * (M + 3 * N);
    T* f_buf = vec_base;
    T* g_buf = vec_base + M;
    T* dx_buf = g_buf + N;
    T* diag_save = dx_buf + N;

    if (do_init) {
        if (tid == 0) {
            uint64_t st = seed_base + (uint64_t)bid * 0x9e3779b97f4a7c15ULL;
            double sc = (bid & 1) ? (init_scale * 1.6) : init_scale;
            for (int i = 0; i < N; ++i) {
                double v = rng_normal(st) * sc;
                if (v > box) v = box;
                if (v < -box) v = -box;
                x[i] = (T)v;
            }
        }
        __syncthreads();
    }

    eval_factors(spec, x, s_fac, tid);
    T cur_ss = compute_res_l2_sq(spec, s_fac, f_buf, s_red, tid);
    T local_x2 = (T)0;
    for (int i = tid; i < N; i += BLOCK_SIZE) local_x2 += x[i] * x[i];
    s_red[tid] = local_x2;
    __syncthreads();
    for (int s = BLOCK_SIZE / 2; s > 0; s >>= 1) {
        if (tid < s) s_red[tid] += s_red[tid + s];
        __syncthreads();
    }
    T cur_obj = cur_ss + (T)reg_l2 * s_red[0];
    __syncthreads();

    T lam = (T)1e-2;
    T stop_ss = (T)(stop_tol * stop_tol);

    for (int it = 0; it < max_iters; ++it) {
        if (cur_ss < stop_ss) break;

        compute_res_and_jac(spec, s_fac, f_buf, J, tid);

        for (int i = tid; i < N; i += BLOCK_SIZE) {
            T acc = (T)0;
            for (int e = 0; e < M; ++e) {
                acc += J[(size_t)e * N + i] * f_buf[e];
            }
            g_buf[i] = -(acc + (T)reg_l2 * x[i]);
        }

        int total_lo = N * (N + 1) / 2;
        for (int idx = tid; idx < total_lo; idx += BLOCK_SIZE) {
            int i = (int)((sqrtf((float)(8 * idx + 1)) - 1.0f) * 0.5f);
            while ((i + 1) * (i + 2) / 2 <= idx) ++i;
            while (i * (i + 1) / 2 > idx) --i;
            int j = idx - i * (i + 1) / 2;
            T acc = (T)0;
            for (int e = 0; e < M; ++e) {
                acc += J[(size_t)e * N + i] * J[(size_t)e * N + j];
            }
            H[(size_t)i * N + j] = acc;
            if (i != j) H[(size_t)j * N + i] = acc;
        }
        __syncthreads();

        for (int i = tid; i < N; i += BLOCK_SIZE) {
            diag_save[i] = H[(size_t)i * N + i];
        }
        __syncthreads();

        int accepted = 0;
        for (int retry = 0; retry < 12; ++retry) {
            if (retry > 0) {
                for (int idx = tid; idx < total_lo; idx += BLOCK_SIZE) {
                    int i = (int)((sqrtf((float)(8 * idx + 1)) - 1.0f) * 0.5f);
                    while ((i + 1) * (i + 2) / 2 <= idx) ++i;
                    while (i * (i + 1) / 2 > idx) --i;
                    int j = idx - i * (i + 1) / 2;
                    if (i != j) H[(size_t)i * N + j] = H[(size_t)j * N + i];
                }
                __syncthreads();
            }
            for (int i = tid; i < N; i += BLOCK_SIZE) {
                T d0 = diag_save[i];
                T dmax = d0 > (T)1e-6 ? d0 : (T)1e-6;
                T damp = lam * (dmax + (T)1e-4) + (T)reg_l2;
                H[(size_t)i * N + i] = d0 + damp;
            }
            __syncthreads();

            int ok = parallel_cholesky(H, N, &s_ok, tid);
            if (!ok) {
                lam *= (T)5.0;
                if (lam > (T)1e11) break;
                continue;
            }

            cholesky_solve(H, g_buf, dx_buf, N, tid);

            T l_x2 = (T)0;
            int l_oob = 0;
            for (int i = tid; i < N; i += BLOCK_SIZE) {
                T v = x[i] + dx_buf[i];
                if (!isfinite(v) || fabs((double)v) > box) {
                    l_oob = 1;
                }
                dx_buf[i] = v;
                l_x2 += v * v;
            }
            s_red[tid] = l_x2;
            if (tid == 0) s_ok = 1;
            __syncthreads();
            if (l_oob) atomicExch(&s_ok, 0);
            for (int s = BLOCK_SIZE / 2; s > 0; s >>= 1) {
                if (tid < s) s_red[tid] += s_red[tid + s];
                __syncthreads();
            }
            int in_box = s_ok;
            T try_x2 = s_red[0];
            __syncthreads();

            if (!in_box) {
                lam *= (T)5.0;
                if (lam > (T)1e11) break;
                continue;
            }

            eval_factors(spec, dx_buf, s_fac, tid);
            T try_ss = compute_res_l2_sq(spec, s_fac, f_buf, s_red, tid);
            T try_obj = try_ss + (T)reg_l2 * try_x2;

            if (try_obj < cur_obj) {
                for (int i = tid; i < N; i += BLOCK_SIZE) x[i] = dx_buf[i];
                cur_ss = try_ss;
                cur_obj = try_obj;
                lam *= (T)0.3;
                if (lam < (T)1e-13) lam = (T)1e-13;
                accepted = 1;
                __syncthreads();
                break;
            } else {
                lam *= (T)5.0;
                if (lam > (T)1e11) break;
            }
        }
        if (!accepted) {
            eval_factors(spec, x, s_fac, tid);
            if (lam > (T)1e10) break;
        }
    }

    eval_factors(spec, x, s_fac, tid);
    T final_ss = compute_res_l2_sq(spec, s_fac, f_buf, s_red, tid);
    if (tid == 0) {
        d_res_l2[bid] = sqrt((double)final_ss);
        double max_tn = 0.0;
        for (int r = 0; r < spec.rank; ++r) {
            double nu = 0.0, nv = 0.0, nw = 0.0;
            for (int i = 0; i < 8; ++i) {
                double u = (double)s_fac[(r * 3 + 0) * 8 + i];
                double v = (double)s_fac[(r * 3 + 1) * 8 + i];
                double w = (double)s_fac[(r * 3 + 2) * 8 + i];
                nu += u * u; nv += v * v; nw += w * w;
            }
            double tn = cbrt(sqrt(nu) * sqrt(nv) * sqrt(nw));
            if (tn > max_tn) max_tn = tn;
        }
        d_max_norm[bid] = max_tn;
    }
}

static int lm_batch(
    int rank,
    int n_vars,
    int n_eqs,
    int total_nnz,
    const EqEntry* h_eqs,
    const int32_t* h_row_ptr,
    const int32_t* h_col_var,
    const float* h_col_coef,
    int n_starts,
    int s1_iters,
    int s2_topk,
    int s2_iters,
    double box,
    double reg_l2,
    double init_scale,
    uint64_t seed_base,
    const double* initial,
    // Outputs: top K solutions (K = min(n_starts, max(s2_topk, 1)))
    double* out_x,       // [K * n_vars]
    double* out_res_l2,  // [K]
    double* out_max_tn,  // [K]
    double* out_time_s
) {
    DeviceSpec d_spec;
    d_spec.rank = rank;
    d_spec.n_vars = n_vars;
    d_spec.n_eqs = n_eqs;
    d_spec.total_nnz = total_nnz;

    CUDA_CHECK(cudaMalloc(&d_spec.eqs, sizeof(EqEntry) * n_eqs));
    CUDA_CHECK(cudaMalloc(&d_spec.row_ptr, sizeof(int) * (rank * 24 + 1)));
    CUDA_CHECK(cudaMalloc(&d_spec.col_var, sizeof(int) * total_nnz));
    CUDA_CHECK(cudaMalloc(&d_spec.col_coef, sizeof(float) * total_nnz));
    CUDA_CHECK(cudaMemcpy(d_spec.eqs, h_eqs, sizeof(EqEntry) * n_eqs, cudaMemcpyHostToDevice));
    CUDA_CHECK(cudaMemcpy(d_spec.row_ptr, h_row_ptr, sizeof(int) * (rank * 24 + 1), cudaMemcpyHostToDevice));
    CUDA_CHECK(cudaMemcpy(d_spec.col_var, h_col_var, sizeof(int) * total_nnz, cudaMemcpyHostToDevice));
    CUDA_CHECK(cudaMemcpy(d_spec.col_coef, h_col_coef, sizeof(float) * total_nnz, cudaMemcpyHostToDevice));

    size_t per_start_f32 = ((size_t)n_eqs * n_vars + (size_t)n_vars * n_vars
                           + n_eqs + 4 * n_vars) * sizeof(float);
    int max_chunk = initial ? 1 : (int)std::min<size_t>(
        n_starts,
        std::max<size_t>(64, (4ULL << 30) / std::max<size_t>(per_start_f32, 1))
    );

    float *d_x1 = nullptr, *d_J1 = nullptr, *d_H1 = nullptr, *d_v1 = nullptr;
    double *d_res1 = nullptr, *d_tn1 = nullptr;
    CUDA_CHECK(cudaMalloc(&d_x1, (size_t)max_chunk * n_vars * sizeof(float)));
    CUDA_CHECK(cudaMalloc(&d_J1, (size_t)max_chunk * n_eqs * n_vars * sizeof(float)));
    CUDA_CHECK(cudaMalloc(&d_H1, (size_t)max_chunk * n_vars * n_vars * sizeof(float)));
    CUDA_CHECK(cudaMalloc(&d_v1, (size_t)max_chunk * (n_eqs + 3 * n_vars) * sizeof(float)));
    CUDA_CHECK(cudaMalloc(&d_res1, (size_t)max_chunk * sizeof(double)));
    CUDA_CHECK(cudaMalloc(&d_tn1, (size_t)max_chunk * sizeof(double)));

    struct Candidate {
        double res;
        double tn;
        std::vector<double> x;
    };
    int keep_k = std::min(n_starts, std::max(s2_topk, 1));
    std::vector<Candidate> top_cands;
    top_cands.reserve(keep_k * 2);

    cudaEvent_t ev0, ev1;
    cudaEventCreate(&ev0);
    cudaEventCreate(&ev1);
    cudaEventRecord(ev0);

    for (int off = 0; !initial && off < n_starts; off += max_chunk) {
        int cnt = std::min(max_chunk, n_starts - off);
        lm_batch_kernel<float><<<cnt, BLOCK_SIZE>>>(
            d_spec, d_x1, d_J1, d_H1, d_v1, d_res1, d_tn1,
            cnt, s1_iters, box, reg_l2, init_scale,
            seed_base + (uint64_t)off, 1, 1e-5
        );
        CUDA_CHECK(cudaGetLastError());
        CUDA_CHECK(cudaDeviceSynchronize());

        std::vector<double> h_res(cnt), h_tn(cnt);
        std::vector<float> h_x((size_t)cnt * n_vars);
        CUDA_CHECK(cudaMemcpy(h_res.data(), d_res1, cnt * sizeof(double), cudaMemcpyDeviceToHost));
        CUDA_CHECK(cudaMemcpy(h_tn.data(), d_tn1, cnt * sizeof(double), cudaMemcpyDeviceToHost));
        CUDA_CHECK(cudaMemcpy(h_x.data(), d_x1, (size_t)cnt * n_vars * sizeof(float), cudaMemcpyDeviceToHost));

        std::vector<int> idx(cnt);
        for (int i = 0; i < cnt; ++i) idx[i] = i;
        std::sort(idx.begin(), idx.end(), [&](int a, int b) {
            double ra = std::isfinite(h_res[a]) ? h_res[a] : 1e30;
            double rb = std::isfinite(h_res[b]) ? h_res[b] : 1e30;
            return ra < rb;
        });
        int take = std::min(cnt, keep_k);
        for (int k = 0; k < take; ++k) {
            int i = idx[k];
            Candidate c;
            c.res = std::isfinite(h_res[i]) ? h_res[i] : 1e30;
            c.tn = h_tn[i];
            c.x.resize(n_vars);
            for (int v = 0; v < n_vars; ++v) c.x[v] = (double)h_x[(size_t)i * n_vars + v];
            top_cands.push_back(std::move(c));
        }
        std::sort(top_cands.begin(), top_cands.end(), [](const Candidate& a, const Candidate& b) {
            return a.res < b.res;
        });
        if ((int)top_cands.size() > keep_k) top_cands.resize(keep_k);
    }

    cudaFree(d_x1);
    cudaFree(d_J1);
    cudaFree(d_H1);
    cudaFree(d_v1);
    cudaFree(d_res1);
    cudaFree(d_tn1);

    // Stage 2: FP64 unregularized LM polish on top_cands
    int K = initial ? n_starts : (int)top_cands.size();
    std::vector<double> h_x2((size_t)K * n_vars);
    for (int k = 0; k < K; ++k) {
        const double* seed = initial ? initial + (size_t)k * n_vars : top_cands[k].x.data();
        memcpy(h_x2.data() + (size_t)k * n_vars, seed, n_vars * sizeof(double));
    }

    double *d_x2 = nullptr, *d_J2 = nullptr, *d_H2 = nullptr, *d_v2 = nullptr;
    double *d_res2 = nullptr, *d_tn2 = nullptr;
    CUDA_CHECK(cudaMalloc(&d_x2, (size_t)K * n_vars * sizeof(double)));
    CUDA_CHECK(cudaMalloc(&d_J2, (size_t)K * n_eqs * n_vars * sizeof(double)));
    CUDA_CHECK(cudaMalloc(&d_H2, (size_t)K * n_vars * n_vars * sizeof(double)));
    CUDA_CHECK(cudaMalloc(&d_v2, (size_t)K * (n_eqs + 3 * n_vars) * sizeof(double)));
    CUDA_CHECK(cudaMalloc(&d_res2, (size_t)K * sizeof(double)));
    CUDA_CHECK(cudaMalloc(&d_tn2, (size_t)K * sizeof(double)));
    CUDA_CHECK(cudaMemcpy(d_x2, h_x2.data(), (size_t)K * n_vars * sizeof(double), cudaMemcpyHostToDevice));

    if (s2_iters > 0 && K > 0) {
        lm_batch_kernel<double><<<K, BLOCK_SIZE>>>(
            d_spec, d_x2, d_J2, d_H2, d_v2, d_res2, d_tn2,
            K, s2_iters, box, 0.0, 1.0, seed_base, 0, 1e-14
        );
        CUDA_CHECK(cudaGetLastError());
        CUDA_CHECK(cudaDeviceSynchronize());
    }

    cudaEventRecord(ev1);
    cudaEventSynchronize(ev1);
    float ms = 0.0f;
    cudaEventElapsedTime(&ms, ev0, ev1);

    std::vector<double> h_res2(K), h_tn2(K);
    CUDA_CHECK(cudaMemcpy(h_res2.data(), d_res2, K * sizeof(double), cudaMemcpyDeviceToHost));
    CUDA_CHECK(cudaMemcpy(h_tn2.data(), d_tn2, K * sizeof(double), cudaMemcpyDeviceToHost));
    CUDA_CHECK(cudaMemcpy(h_x2.data(), d_x2, (size_t)K * n_vars * sizeof(double), cudaMemcpyDeviceToHost));

    // Sort Stage-2 results by res_l2 ascending
    std::vector<int> ord(K);
    for (int k = 0; k < K; ++k) ord[k] = k;
    std::sort(ord.begin(), ord.end(), [&](int a, int b) {
        double ra = std::isfinite(h_res2[a]) ? h_res2[a] : 1e30;
        double rb = std::isfinite(h_res2[b]) ? h_res2[b] : 1e30;
        return ra < rb;
    });

    for (int k = 0; k < K; ++k) {
        int src = ord[k];
        out_res_l2[k] = h_res2[src];
        out_max_tn[k] = h_tn2[src];
        memcpy(out_x + (size_t)k * n_vars, h_x2.data() + (size_t)src * n_vars, n_vars * sizeof(double));
    }
    *out_time_s = (double)ms / 1000.0;

    cudaFree(d_x2);
    cudaFree(d_J2);
    cudaFree(d_H2);
    cudaFree(d_v2);
    cudaFree(d_res2);
    cudaFree(d_tn2);
    cudaFree(d_spec.eqs);
    cudaFree(d_spec.row_ptr);
    cudaFree(d_spec.col_var);
    cudaFree(d_spec.col_coef);
    cudaEventDestroy(ev0);
    cudaEventDestroy(ev1);
    return 0;
}

extern "C" int oct_gpu_init_blocking() {
    // Must run in the CUDA feeder process before its first runtime API call.
    CUDA_CHECK(cudaSetDeviceFlags(cudaDeviceScheduleBlockingSync));
    return 0;
}

extern "C" int oct_gpu_lm_batch(
    int rank, int n_vars, int n_eqs, int nnz, const EqEntry* eqs,
    const int32_t* row, const int32_t* var, const float* coef,
    int starts, int iters, int topk, int polish, double box, double reg,
    double scale, uint64_t seed, double* x, double* res, double* tn, double* seconds
) {
    return lm_batch(rank, n_vars, n_eqs, nnz, eqs, row, var, coef, starts, iters,
                    topk, polish, box, reg, scale, seed, nullptr, x, res, tn, seconds);
}

extern "C" int oct_gpu_lm_seeded(
    int rank, int n_vars, int n_eqs, int nnz, const EqEntry* eqs,
    const int32_t* row, const int32_t* var, const float* coef,
    int count, int polish, double box, uint64_t seed, const double* initial,
    double* x, double* res, double* tn, double* seconds
) {
    return lm_batch(rank, n_vars, n_eqs, nnz, eqs, row, var, coef, count, 0,
                    count, polish, box, 0, 1, seed, initial, x, res, tn, seconds);
}
