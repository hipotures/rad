//! Compiles cuda/oct_batch.cu with nvcc into a static library when the `gpu` feature is enabled.
//! Environment: CUDA_HOME (toolkit root; `source code/env.sh`), OCT_CUDA_ARCH (default sm_89).

use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=cuda/oct_batch.cu");
    println!("cargo:rerun-if-changed=cuda/oct_border.cu");
    println!("cargo:rerun-if-env-changed=CUDA_HOME");
    println!("cargo:rerun-if-env-changed=OCT_CUDA_ARCH");
    if env::var_os("CARGO_FEATURE_GPU").is_none() {
        return;
    }
    let cuda = env::var("CUDA_HOME")
        .expect("CUDA_HOME must point to the CUDA toolkit (source code/env.sh), or build with --no-default-features");
    let arch = env::var("OCT_CUDA_ARCH").unwrap_or_else(|_| "sm_89".into());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let lib = out.join("liboctgpu.a");
    let stamp = out.join(".nvcc_stamp");
    let want_stamp = format!("{arch}_v2_border\n");
    let cu1_mtime = fs::metadata("cuda/oct_batch.cu").and_then(|m| m.modified()).ok();
    let cu2_mtime = fs::metadata("cuda/oct_border.cu").and_then(|m| m.modified()).ok();
    let lib_mtime = fs::metadata(&lib).and_then(|m| m.modified()).ok();
    let fresh = lib.is_file()
        && fs::read_to_string(&stamp).ok().as_deref() == Some(want_stamp.as_str())
        && match (cu1_mtime, cu2_mtime, lib_mtime) {
            (Some(c1), Some(c2), Some(l)) => l >= c1 && l >= c2,
            _ => false,
        };
    if !fresh {
        let status = Command::new(format!("{cuda}/bin/nvcc"))
            .args(["-O3", "--std=c++17", &format!("-arch={arch}"), "-lineinfo", "-Xcompiler", "-fPIC"])
            .args(["-lib", "cuda/oct_batch.cu", "cuda/oct_border.cu", "-o"])
            .arg(&lib)
            .status()
            .expect("failed to run nvcc");
        assert!(status.success(), "nvcc failed");
        let _ = fs::write(&stamp, want_stamp);
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=octgpu");
    println!("cargo:rustc-link-search=native={cuda}/lib64");
    println!("cargo:rustc-link-lib=static=cudart_static");
    for l in ["stdc++", "dl", "rt", "pthread"] {
        println!("cargo:rustc-link-lib=dylib={l}");
    }
}
