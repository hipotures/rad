//! Compiles cuda/cwc_gpu.cu with nvcc into a static library when the `gpu` feature is enabled.
//! Environment: CUDA_HOME (toolkit root; defaults to the existing local CUDA 13.4.3 install),
//! CWC_CUDA_ARCH (default sm_89), CWC_NVCC_DEFS (extra whitespace-separated nvcc arguments).

use std::{env, fs, path::{Path, PathBuf}, process::Command};

const DEFAULT_CUDA_HOME: &str =
    "/home/user/DEV/rad/matrix-multiplication-flip-graph/work/envs/cuda-13.4.3";

/// Minimal pure-Rust SHA-256 (FIPS 180-4) for deterministic build provenance (zero crates).
fn sha256_update_and_finish(chunks: &[&[u8]]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut data = Vec::new();
    for c in chunks {
        data.extend_from_slice(c);
    }
    let bit_len = (data.len() as u64) * 8;
    data.push(0x80);
    while (data.len() % 64) != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());
    for block in data.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, &val) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&val.to_be_bytes());
    }
    out
}

fn compute_source_tree_sha256() -> String {
    let mut files: Vec<PathBuf> = vec![PathBuf::from("Cargo.toml"), PathBuf::from("build.rs")];
    for dir in ["rs", "cuda"] {
        if let Ok(rd) = fs::read_dir(dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_file() {
                    files.push(p);
                }
            }
        }
    }
    files.sort();
    let mut blob = Vec::new();
    for p in &files {
        println!("cargo:rerun-if-changed={}", p.display());
        let name = p.to_string_lossy();
        blob.extend_from_slice(name.as_bytes());
        blob.push(0);
        if let Ok(bytes) = fs::read(p) {
            blob.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            blob.extend_from_slice(&bytes);
        }
    }
    let digest = sha256_update_and_finish(&[&blob]);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    let _ = Path::new(".");
    hex
}

fn main() {
    let src_hash = compute_source_tree_sha256();
    println!("cargo:rustc-env=CWC_SOURCE_SHA256={src_hash}");
    println!("cargo:rerun-if-changed=cuda/cwc_gpu.cu");
    println!("cargo:rerun-if-changed=cuda/mode_b.cu");
    println!("cargo:rerun-if-env-changed=CUDA_HOME");
    println!("cargo:rerun-if-env-changed=CWC_CUDA_ARCH");
    println!("cargo:rerun-if-env-changed=CWC_NVCC_DEFS");
    if env::var_os("CARGO_FEATURE_GPU").is_none() {
        return;
    }
    let cuda = env::var("CUDA_HOME").unwrap_or_else(|_| DEFAULT_CUDA_HOME.to_string());
    let nvcc = format!("{cuda}/bin/nvcc");
    assert!(
        PathBuf::from(&nvcc).is_file(),
        "nvcc not found at {nvcc}; set CUDA_HOME or build with --no-default-features"
    );
    let arch = env::var("CWC_CUDA_ARCH").unwrap_or_else(|_| "sm_89".into());
    let defs = env::var("CWC_NVCC_DEFS").unwrap_or_default();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let lib = out.join("libcwcgpu.a");
    let stamp = out.join(".nvcc_stamp");
    let want_stamp = format!("{arch}\n{defs}\n");
    let cu1_mtime = fs::metadata("cuda/cwc_gpu.cu").and_then(|m| m.modified()).ok();
    let cu2_mtime = fs::metadata("cuda/mode_b.cu").and_then(|m| m.modified()).ok();
    let lib_mtime = fs::metadata(&lib).and_then(|m| m.modified()).ok();
    let fresh = lib.is_file()
        && fs::read_to_string(&stamp).ok().as_deref() == Some(want_stamp.as_str())
        && match (cu1_mtime, cu2_mtime, lib_mtime) {
            (Some(c1), Some(c2), Some(l)) => l >= c1 && l >= c2,
            _ => false,
        };
    if !fresh {
        let status = Command::new(&nvcc)
            .args([
                "-O3",
                "--std=c++17",
                &format!("-arch={arch}"),
                "-lineinfo",
                "-Xcompiler",
                "-fPIC",
            ])
            .args(defs.split_whitespace())
            .args(["-Xptxas", "-warn-spills", "-lib", "cuda/cwc_gpu.cu", "cuda/mode_b.cu", "-o"])
            .arg(&lib)
            .status()
            .expect("failed to run nvcc");
        assert!(status.success(), "nvcc failed");
        let _ = fs::write(&stamp, want_stamp);
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=cwcgpu");
    println!("cargo:rustc-link-search=native={cuda}/lib64");
    println!("cargo:rustc-link-lib=static=cudart_static");
    for l in ["stdc++", "dl", "rt", "pthread"] {
        println!("cargo:rustc-link-lib=dylib={l}");
    }
}
