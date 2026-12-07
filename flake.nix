{
  description = "rocky - opinionated NixOS fleet deployment tool";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

    deploy-rs.url = "github:serokell/deploy-rs/45ba3f8c5cb28396fff71671806e2550b464ac86";
    deploy-rs.inputs.nixpkgs.follows = "nixpkgs";

    disko.url = "github:nix-community/disko/725ea35e410ad83be4931d1bff7e090eacaf3563";
    disko.inputs.nixpkgs.follows = "nixpkgs";

    agenix.url = "github:ryantm/agenix/3daa710894355fa2fad8243380af373a2b4046ef";
    agenix.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
      self,
      nixpkgs,
      deploy-rs,
      agenix,
      ...
    }:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          cargoToml = fromTOML (builtins.readFile ./Cargo.toml);
          runtimeDeps = [
            pkgs.age
            pkgs.git
            pkgs.nixos-anywhere
            pkgs.openssh
            deploy-rs.packages.${system}.deploy-rs
            agenix.packages.${system}.default
          ];
          rocky = pkgs.rustPlatform.buildRustPackage {
            pname = cargoToml.package.name;
            version = cargoToml.workspace.package.version;
            src = self;

            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "rocky"
            ];

            # Tests invoke nix-instantiate/git/HOME state; run via `cargo test` in CI.
            doCheck = false;

            nativeBuildInputs = [
              pkgs.installShellFiles
              pkgs.makeBinaryWrapper
            ];

            postInstall =
              nixpkgs.lib.optionalString
                (pkgs.stdenv.buildPlatform.canExecute pkgs.stdenv.hostPlatform)
                ''
                  installShellCompletion --cmd rocky \
                    --bash <($out/bin/rocky completion bash) \
                    --zsh <($out/bin/rocky completion zsh) \
                    --fish <($out/bin/rocky completion fish)
                ''
              + ''
                wrapProgram $out/bin/rocky \
                  --prefix PATH : ${nixpkgs.lib.makeBinPath runtimeDeps}
              '';

            meta = {
              description = "Opinionated NixOS fleet deployment tool";
              homepage = "https://github.com/elliot14A/rocky";
              license = nixpkgs.lib.licenses.mit;
              mainProgram = "rocky";
              platforms = supportedSystems;
            };
          };
        in
        {
          inherit rocky;
          default = rocky;
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = [
              pkgs.cargo
              pkgs.rustc
              pkgs.clippy
              pkgs.rustfmt
              deploy-rs.packages.${system}.deploy-rs
              agenix.packages.${system}.default
              pkgs.age
              pkgs.nixos-anywhere
              pkgs.nixfmt
              pkgs.headscale
              (if pkgs.stdenv.isLinux then pkgs.qemu_kvm else pkgs.qemu)
            ];
          };
        }
      );

      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt);
    };
}
