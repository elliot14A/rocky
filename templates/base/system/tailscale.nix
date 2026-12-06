{
  config,
  environment,
  fleet ? { },
  lib ? {
    mkIf = cond: val: if cond then val else { };
  },
  ...
}:

let
  loginServer = fleet.settings.tailscaleLoginServer or null;
  loginFlags = if loginServer != null then [ "--login-server=${loginServer}" ] else [ ];
  authKeyPath = ../environments + "/${environment}/secrets/tailscale-authkey.age";
  hasAuthKey = builtins.pathExists authKeyPath;
in
{
  age.secrets = lib.mkIf hasAuthKey {
    "tailscale-authkey".file = authKeyPath;
  };

  services.tailscale = {
    enable = true;
    authKeyFile = lib.mkIf hasAuthKey config.age.secrets."tailscale-authkey".path;
    # Tailscale SSH (--ssh) is intentionally not enabled: it would open a
    # second SSH auth path outside of the hardened services.openssh config
    # below, with no ACL policy in this repo to constrain it.
    extraUpFlags = loginFlags;
  };

  services.resolved.enable = true;
}
