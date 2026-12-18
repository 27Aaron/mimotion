{
  lib,
  rustPlatform,
  stdenv,
  frontend,
  supportedSystems,
  version,
}:

rustPlatform.buildRustPackage {
  pname = "mimotion";
  inherit version;
  src = ../../.;
  cargoLock.lockFile = ../../backend/Cargo.lock;
  buildAndTestSubdir = "backend";
  dontCargoUseSystemLibs = true;

  postPatch = ''
    cp backend/Cargo.lock Cargo.lock
  '';

  preBuild = ''
    rm -rf frontend/dist
    cp -r ${frontend}/dist frontend/dist
    export MIMOTION_SKIP_FRONTEND_BUILD=1
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p $out/bin
    cp target/${stdenv.hostPlatform.rust.rustcTarget}/release/mimotion $out/bin/mimotion
    runHook postInstall
  '';

  meta = with lib; {
    description = "Xiaomi/Zepp auto step counter service";
    homepage = "https://github.com/27Aaron/mimotion";
    license = licenses.gpl3Only;
    mainProgram = "mimotion";
    platforms = supportedSystems;
  };
}
