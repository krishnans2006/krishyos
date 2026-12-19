{
  description = "KrishyOS RISC-V development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    fenix = {
      url = "github:nix-community/fenix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, fenix, ... }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};

      qemuRiscv64 = pkgs.qemu.override {
        minimal = true;
        hostCpuTargets = [ "riscv64-softmmu" ];
      };
      qemu = qemuRiscv64.overrideAttrs (previousAttrs: {
        patches = previousAttrs.patches ++ [ ./tools/qemu.patch ];
      });

      toolchain = fenix.packages.${system}.complete.withComponents [
        "cargo"
        "clippy"
        "llvm-tools"
        "rust-src"
        "rustc"
        "rustfmt"
      ];
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        packages = [
          toolchain
          qemu
          pkgs.gdb
          pkgs.dtc
          pkgs.screen
        ];

        # Cargo appends the ELF and any arguments after `--`
        env.CARGO_TARGET_RISCV64IMAC_UNKNOWN_NONE_ELF_RUNNER = "${qemu}/bin/qemu-system-riscv64 -readconfig ${./tools/qemu.cfg} -nographic -serial mon:stdio -serial pty -kernel";
      };
    };
}
