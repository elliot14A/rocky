let
  pkgs = import <nixpkgs> { };
  lib = pkgs.lib;
  evalConfig = import (<nixpkgs> + "/nixos/lib/eval-config.nix");

  evalProvider =
    provider:
    let
      sys = evalConfig {
        system = "x86_64-linux";
        specialArgs = {
          hostName = "test-${provider}";
          hostConfig = {
            services = { };
          };
        };
        modules = [
          ../../templates/base/system/firewall.nix
          ../../templates/providers/${provider}/hardware.nix
          {
            fileSystems."/" = {
              device = "/dev/sda1";
              fsType = "ext4";
            };
            system.stateVersion = "25.05";
          }
        ];
      };
      cfg = sys.config;
      imdsTable = cfg.networking.nftables.tables.rocky_imds_block or { };
      content = imdsTable.content or "";
    in
    (cfg.networking.nftables.enable == true)
    && (cfg.networking.nftables.tables ? rocky_imds_block)
    && (imdsTable.family == "ip")
    && (lib.hasInfix "ip daddr 169.254.169.254 meta skuid != 0 counter drop" content)
    && (lib.hasInfix "ip daddr 169.254.169.254 counter drop" content);

  hetznerOk = evalProvider "hetzner";
  gvmOk = evalProvider "gvm";
  oracleOk = evalProvider "oracle";
in
assert hetznerOk;
assert gvmOk;
assert oracleOk;
{
  passed = true;
}
