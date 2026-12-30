{ callPackage, ... }:
{
  cage = callPackage ./cage { };
  drm-lease-manager = callPackage ./drm-lease-manager { };
  libtoml = callPackage ./libtoml { };
  niri = callPackage ./niri { };
  inherit (callPackage ./sway { }) sway sway-unwrapped;
  inherit (callPackage ./wlroots { }) wlroots wlroots_0_19;
}
