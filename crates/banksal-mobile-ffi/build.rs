fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        // `oboe-sys` mengompilasi C++ (`liboboe.a`) yang membutuhkan simbol runtime C++
        // (`__cxa_pure_virtual`, `operator new/delete`, `std::runtime_error`, dll.).
        // Gunakan `c++_static` + `c++abi` (tersedia sebagai `.a` di sysroot NDK) agar
        // `libbanksal_mobile_ffi.so` mandiri 100% tanpa perlu memaketkan `libc++_shared.so`.
        println!("cargo:rustc-link-lib=c++_static");
        println!("cargo:rustc-link-lib=c++abi");
    }
}
