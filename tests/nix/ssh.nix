let
  evalSsh = import ../../templates/base/system/ssh.nix { };

  rockyUser = evalSsh.users.users.rocky;
  isNotInWheel = !(builtins.elem "wheel" (rockyUser.extraGroups or [ ]));
  hasJournalAccess = builtins.elem "systemd-journal" (rockyUser.extraGroups or [ ]);
  hasNoBlanketSudo =
    !(evalSsh ? security.sudo.wheelNeedsPassword) || evalSsh.security.sudo.wheelNeedsPassword != false;

  extraRules = evalSsh.security.sudo.extraRules or [ ];
  rockyRule = builtins.head (builtins.filter (r: builtins.elem "rocky" (r.users or [ ])) extraRules);
  commands = rockyRule.commands or [ ];

  hasActivateRsRule = builtins.any (
    c: c.command == "/nix/store/*/activate-rs *" && builtins.elem "NOPASSWD" (c.options or [ ])
  ) commands;
  hasCanaryRmRule = builtins.any (
    c:
    c.command == "/run/current-system/sw/bin/rm /tmp/deploy-rs-canary-*"
    && builtins.elem "NOPASSWD" (c.options or [ ])
  ) commands;

  exactlyTwoCommands = builtins.length commands == 2;
in
assert isNotInWheel;
assert hasJournalAccess;
assert hasNoBlanketSudo;
assert hasActivateRsRule;
assert hasCanaryRmRule;
assert exactlyTwoCommands;
{
  passed = true;
}
