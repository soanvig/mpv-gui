default:

icons:
    nix run nixpkgs#icon-library

blueprint-compile:
    blueprint-compiler batch-compile ./resources/compiled ./blueprints ./blueprints/*.blp

test-nix-build:
    nix build -L
