{ callPackage, cage }:
cage.override {
  inherit (callPackage ../wlroots { }) wlroots_0_20;
}
