let
  pkgs = import <nixpkgs> { };

  evalBaseline = import ../../templates/base/system/baseline.nix { inherit pkgs; };
  trustedUsers = evalBaseline.nix.settings.trusted-users;
in
assert trustedUsers == [ "root" "rocky" ];
{
  passed = true;
}
