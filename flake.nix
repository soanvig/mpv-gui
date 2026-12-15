{
  description = "Rust flake";
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-25.11";
  };

  outputs = { self, nixpkgs, ... }@inputs:
    let
     system = "x86_64-linux";
     pkgs = import nixpkgs { inherit system; };
    in
    {
      devShells.${system}.default = with pkgs; mkShell {
        buildInputs = [ cargo rustc rustfmt pre-commit rustPackages.clippy ];
        RUST_SRC_PATH = rustPlatform.rustLibSrc;
        shellHook = ''
          exec fish
        '';
      };
    };
}
