{
  description = "Rust flake";
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-26.11";
  };

  outputs = { self, nixpkgs, ... }@inputs:
    let
     system = "x86_64-linux";
     pkgs = import nixpkgs { inherit system; };
     cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
    in
    {
      packages.${system}.default = pkgs.rustPlatform.buildRustPackage rec {
        pname = cargoToml.package.name;
        version = cargoToml.package.version;

        src = ./.;

        cargoLock = {
          lockFile = ./Cargo.lock;
        };

        nativeBuildInputs = with pkgs; [
          pkg-config
          gtk4
          libadwaita
          pango
          just
          blueprint-compiler
        ];

        buildInputs = with pkgs; [
          gtk4
          libadwaita
        ];

        dontUseJustBuild = true;
        dontUseJustCheck = true;
        dontUseJustInstall = true;
      };

      devShells.${system}.default = with pkgs; mkShell {
        packages = with pkgs; [
          cargo
          rustc
          rustfmt
          pre-commit
          rustPackages.clippy
          rust-analyzer
          blueprint-compiler

          pkg-config
          gtk4
          libadwaita
        ];

        RUST_SRC_PATH = rustPlatform.rustLibSrc;
        shellHook = ''
          exec fish
        '';
      };
    };
}
