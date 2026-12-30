{
  description = "KrishyOS RISC-V development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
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

      # Cargo's build-std needs nightly to rebuild core
      toolchain = fenix.packages.${system}.complete.withComponents [
        "cargo"
        "clippy"
        "llvm-tools"
        "rust-analyzer"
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
          pkgs.tmux
        ];

        env = {
          RUST_SRC_PATH = "${toolchain}/lib/rustlib/src/rust/library";

          CARGO_TARGET_RISCV64IMAC_UNKNOWN_NONE_ELF_RUNNER = pkgs.writeShellScript "qemu-runner" ''
            uart1=pty

            # For non-release builds, launch tmux with UART1 in a separate pane
            if [[ $(basename "$(dirname "$1")") == debug ]]; then
              if [[ -t 0 && -t 1 && -z "''${TMUX_PANE:-}" ]]; then
                exec ${pkgs.tmux}/bin/tmux new-session -c "$PWD" -e "CARGO_MANIFEST_DIR=$CARGO_MANIFEST_DIR" "$0" "$@"
              fi

              uart1_dir=$(mktemp -d /tmp/krishyos-uart1.XXXXXX) || exit 1
              uart1_path="$uart1_dir/uart1"
              trap 'rm -rf -- "$uart1_dir"' EXIT
              if [[ -n "''${TMUX_PANE:-}" ]]; then
                ${pkgs.tmux}/bin/tmux split-window -dv -t "$TMUX_PANE" ${pkgs.socat}/bin/socat STDIO,rawer "UNIX-CONNECT:$uart1_path,retry=50,interval=0.1" || exit 1
                uart1="unix:$uart1_path,server=on,wait=on"
                exec 2> >(${pkgs.gnugrep}/bin/grep --line-buffered -Fv 'info: QEMU waiting for connection on:' >&2)
              else
                uart1="file:$uart1_path"
                echo "UART1 log: $uart1_path" >&2
              fi
            fi

            echo 'QEMU: To exit, press Ctrl+A then X' >&2
            "${qemu}/bin/qemu-system-riscv64" -readconfig "$CARGO_MANIFEST_DIR/../tools/qemu.cfg" -nographic -serial mon:stdio -serial "$uart1" -kernel "$@"
          '';
        };
      };
    };
}
