{
  description = "rocky fleet deployment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

    deploy-rs.url = "github:serokell/deploy-rs/1cec0527bd09074bbee6d4461900ce5d58267217";
    deploy-rs.inputs.nixpkgs.follows = "nixpkgs";

    disko.url = "github:nix-community/disko/cedd626e11b635470fa6f9fdb8ad79b0075dd7f9";
    disko.inputs.nixpkgs.follows = "nixpkgs";

    agenix.url = "github:ryantm/agenix/5e5b88a0c8e56f291a108c2fe9934054d9745b2e";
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
