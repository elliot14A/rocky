{
  description = "rocky fleet deployment";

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
      nixpkgs,
      deploy-rs,
      agenix,
      ...
    }@inputs:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;

      config = {
        defaultProvider = "default";
      };

      fleet = import ./lib {
        inherit inputs;
      };
    in
    {
      rockyFleet = true;
      inherit config;
      inherit (fleet) nixosConfigurations deploy;

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = [
              deploy-rs.packages.${system}.deploy-rs
              agenix.packages.${system}.default
              pkgs.age
              pkgs.nixos-anywhere
              pkgs.nixfmt
              pkgs.openssh
            ];
          };
        }
      );

      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt);
    };
}
