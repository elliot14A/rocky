let
  pkgs = import <nixpkgs> { };

  evalDisko =
    swapDevices:
    import ../../templates/partitions/disko.nix {
      inherit (pkgs) lib;
      config = {
        inherit swapDevices;
      };
    };

  assertPassing =
    swapDevices:
    let
      res = evalDisko swapDevices;
    in
    (builtins.length res.assertions == 1) && (builtins.head res.assertions).assertion;

  defaultOk = assertPassing [ ];
  encryptedSwapOk = assertPassing [
    {
      device = "/dev/sda2";
      randomEncryption.enable = true;
    }
  ];
  mapperSwapOk = assertPassing [
    {
      device = "/dev/mapper/cryptswap";
    }
  ];
  unencryptedSwapRejected = !(assertPassing [
    {
      device = "/dev/sda2";
    }
  ]);
in
assert defaultOk;
assert encryptedSwapOk;
assert mapperSwapOk;
assert unencryptedSwapRejected;
{
  passed = true;
}
