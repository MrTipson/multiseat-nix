{
  sway,
  sway-unwrapped,
  callPackage,
}:
let
  patched = sway-unwrapped.override { inherit (callPackage ../wlroots { }) wlroots_0_20; };
in
{
  sway-unwrapped = patched;
  sway = sway.override { sway-unwrapped = patched; };
}
