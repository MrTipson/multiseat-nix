{
  sway,
  sway-unwrapped,
  callPackage,
}:
let
  patched = sway-unwrapped.override { inherit (callPackage ../wlroots { }) wlroots; };
in
{
  sway-unwrapped = patched;
  sway = sway.override { sway-unwrapped = patched; };
}
