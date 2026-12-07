# Home-manager module for Omilia speech-to-text
#
# Provides a systemd user service for autostart.
# Usage: imports = [ omilia.homeManagerModules.default ];
#        services.omilia.enable = true;
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.omilia;
in
{
  imports = [
    (lib.mkRenamedOptionModule [ "services" "handy" "enable" ] [ "services" "omilia" "enable" ])
    (lib.mkRenamedOptionModule [ "services" "handy" "package" ] [ "services" "omilia" "package" ])
  ];

  options.services.omilia = {
    enable = lib.mkEnableOption "Omilia speech-to-text user service";

    package = lib.mkOption {
      type = lib.types.package;
      defaultText = lib.literalExpression "omilia.packages.\${system}.omilia";
      description = "The Omilia package to use.";
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.user.services.omilia = {
      Unit = {
        Description = "Omilia speech-to-text";
        After = [ "graphical-session.target" ];
        PartOf = [ "graphical-session.target" ];
      };
      Service = {
        ExecStart = "${cfg.package}/bin/omilia";
        Restart = "on-failure";
        RestartSec = 5;
      };
      Install.WantedBy = [ "graphical-session.target" ];
    };
  };
}
