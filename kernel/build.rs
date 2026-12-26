fn main() {
    println!("cargo::rerun-if-changed=memory.x");
    println!("cargo::rustc-link-arg-bin=krishyos=-Tmemory.x");
    println!("cargo::rustc-link-arg-bin=krishyos=-Tlink.x");
}
