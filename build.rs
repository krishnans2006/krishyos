fn main() {
    println!("cargo::rerun-if-changed=kernel.ld");
    println!("cargo::rustc-link-arg-bin=krishyos=-Tkernel.ld");
}
