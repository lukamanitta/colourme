{
  description = "colourme — render colour schemes into config files";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      ...
    }:
    let
      lib = nixpkgs.lib;
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];

      eachSystem =
        f:
        lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ (import rust-overlay) ];
            }
          )
        );

      # Only the files cargo needs; avoids dragging in ./target and docs.
      colourmeSrc = lib.fileset.toSource {
        root = ./.;
        fileset = lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          ./src
          ./tests
        ];
      };

      version = "0.2.0";
    in
    {
      packages = eachSystem (
        pkgs:
        let
          rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          rustPlatform = pkgs.makeRustPlatform {
            cargo = rustToolchain;
            rustc = rustToolchain;
          };

          colourme = rustPlatform.buildRustPackage {
            pname = "colourme";
            inherit version;
            src = colourmeSrc;

            cargoHash = "sha256-4osQiJ7qsw9nUgsFroYmW7ECMUR6COzkRKR5o3lEnew=";

            nativeBuildInputs = [ rustToolchain ];

            meta = {
              description = "Render colour scheme templates into config files";
              mainProgram = "colourme";
            };
          };
        in
        {
          inherit colourme;
          default = colourme;
        }
      );

      devShells = eachSystem (
        pkgs:
        let
          rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        in
        {
          default = pkgs.mkShell {
            packages = [ rustToolchain ];
            inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.colourme ];
          };
        }
      );

      formatter = eachSystem (pkgs: pkgs.nixfmt);

      checks = eachSystem (
        pkgs:
        let
          inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) colourme;

          # Reuse the build's vendored deps/toolchain but skip compilation and
          # just run the requested cargo command.
          mkCargoCheck =
            name: command:
            colourme.overrideAttrs (_: {
              pname = "colourme-check-${name}";
              dontCargoBuild = true;
              buildPhase = ":";
              doCheck = true;
              checkPhase = ''
                runHook preCheck
                ${command}
                runHook postCheck
              '';
              installPhase = "mkdir -p $out";
              dontFixup = true;
            });
        in
        {
          # buildRustPackage runs `cargo test` in its check phase.
          build = colourme;
          clippy = mkCargoCheck "clippy" "cargo clippy --offline --all-targets -- -D warnings";
          fmt = mkCargoCheck "fmt" "cargo fmt --check";
        }
      );

      overlays.default = final: prev: {
        colourme = self.packages.${final.stdenv.hostPlatform.system}.default;
      };
    };
}
