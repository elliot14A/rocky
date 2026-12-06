{ ... }:

let
  keys = import ../keys.nix;
in
{
  services.openssh = {
    enable = true;
    openFirewall = false;
    settings = {
      PasswordAuthentication = false;
      KbdInteractiveAuthentication = false;
      PermitRootLogin = "no";
      X11Forwarding = false;
      MaxAuthTries = 3;
    };
  };

  users.users.rocky = {
    isNormalUser = true;
    extraGroups = [ "systemd-journal" ];
    openssh.authorizedKeys.keys = builtins.attrValues keys;
  };

  # rocky is not in wheel. It may only run, passwordlessly, the exact
  # commands deploy-rs needs to activate a new system closure as root.
  security.sudo.extraRules = [
    {
      users = [ "rocky" ];
      commands = [
        {
          command = "/nix/store/*/activate-rs *";
          options = [ "NOPASSWD" ];
        }
        {
          command = "/run/current-system/sw/bin/rm /tmp/deploy-rs-canary-*";
          options = [ "NOPASSWD" ];
        }
      ];
    }
  ];
}
