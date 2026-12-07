# NixOS module for Omilia speech-to-text
#
# Handles system-level configuration that the package wrapper cannot:
#   - legacy /dev/uinput permissions retained for existing configurations
#
# Note: users must add themselves to the "input" group for evdev hotkey access.
#
# Usage in your flake:
#
#   inputs.omilia.url = "github:cjpais/Handy";
#
#   nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
#     modules = [
#       omilia.nixosModules.default
#       { programs.omilia.enable = true; }
#     ];
#   };
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.programs.omilia;
in
{
  imports = [
    (lib.mkRenamedOptionModule [ "programs" "handy" "enable" ] [ "programs" "omilia" "enable" ])
    (lib.mkRenamedOptionModule [ "programs" "handy" "package" ] [ "programs" "omilia" "package" ])
  ];

  options.programs.omilia = {
    enable = lib.mkEnableOption "Omilia offline speech-to-text";

    package = lib.mkOption {
      type = lib.types.package;
      defaultText = lib.literalExpression "omilia.packages.\${system}.omilia";
      description = "The Omilia package to use.";
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ cfg.package ];

    # Retain the previous virtual-input permissions for existing configurations.
    # Default permissions are crw------- root root — open it to the input group.
    services.udev.extraRules = ''
      KERNEL=="uinput", GROUP="input", MODE="0660"
    '';
  };
}
