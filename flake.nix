# The toolchain, the git hooks, the checks, and the package, per ADR-0100 and ADR-0110.
{
  description = "Runs the work of AI agents and a person through a GitHub board and a Todoist inbox";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-parts = {
      url = "github:hercules-ci/flake-parts";
      inputs.nixpkgs-lib.follows = "nixpkgs";
    };
    # A new version is a new tag here.
    tabkit = {
      url = "github:tabmadi/tabkit/v0.36.0";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.flake-parts.follows = "flake-parts";
      # Only the own checks of tabkit read this input, so it adds no second nixpkgs here.
      inputs.nixos-stable.follows = "nixpkgs";
    };
    # The template that this repo came from, per ADR-0102. It is not a flake, and flake.lock pins its commit.
    template = {
      url = "github:tabmadi/github-project-template";
      flake = false;
    };
  };

  outputs =
    inputs@{ flake-parts, tabkit, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      imports = [ tabkit.flakeModules.default ];

      perSystem =
        { pkgs, lib, ... }:
        let
          cargoToml = fromTOML (builtins.readFile ./Cargo.toml);

          # The tests run a fake gh and a local Todoist stub, so no test reaches a real service.
          tabflow = pkgs.rustPlatform.buildRustPackage {
            pname = "tabflow";
            inherit (cargoToml.package) version;
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml
                ./Cargo.lock
                ./src
                ./tests
              ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            # rustls uses aws-lc-rs through ureq, and nixpkgs links aws-lc-sys to the aws-lc package.
            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = [ pkgs.aws-lc ];
            meta.mainProgram = "tabflow";
          };
        in
        {
          packages.default = tabflow;

          tabkit = {
            packages = with pkgs; [
              cargo
              rustc
              clippy
              rustfmt
              rust-analyzer
            ];
            compiler = true;
            hooks.rust = {
              name = "cargo fmt";
              entry = "${pkgs.writeShellScript "cargo-fmt-check" ''
                export PATH=${pkgs.cargo}/bin:${pkgs.rustfmt}/bin:$PATH
                exec cargo fmt --check
              ''}";
              files = "\\.rs$";
              pass_filenames = false;
            };
          };

          checks = {
            build = tabflow;
            lint-rust = tabflow.overrideAttrs (old: {
              pname = "lint-rust";
              nativeBuildInputs = old.nativeBuildInputs ++ [
                pkgs.clippy
                pkgs.rustfmt
              ];
              buildPhase = ''
                cargo fmt --check
                cargo clippy --all-targets --locked --offline -- -D warnings
              '';
              doCheck = false;
              installPhase = "touch $out";
            });
          };
        };
    };
}
