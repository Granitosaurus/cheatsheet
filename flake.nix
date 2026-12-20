{
  description = "One filterable terminal cheatsheet of keyboard shortcuts from several programs";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "cheatsheet-tui";
          version = "0.1.0";
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          meta.mainProgram = "cheatsheet-tui";
        };
      });

      checks = forAllSystems (pkgs: { default = self.packages.${pkgs.system}.default; });
    };
}
