param(
 [ValidateSet('en','ja','zh-CN')][string]$Language='zh-CN',
 [string]$Lean='lean',
 [string]$Packages=''
)
$ErrorActionPreference='Stop'
$previous=$env:LEAN_PATH
function Invoke-CheckedTool {
 $Tool=$args[0]
 $Arguments=@()
 if($args.Length -gt 1){$Arguments=$args[1..($args.Length-1)]}
 & $Tool @Arguments
 if($LASTEXITCODE -ne 0){throw "$Tool failed with exit $LASTEXITCODE"}
}
Push-Location (Split-Path $PSScriptRoot -Parent)
try{
 foreach($line in Get-Content SHA256SUMS){
   if($line -notmatch '^([a-f0-9]{64})  (.+)$'){throw 'checksum format'}
   $path=$Matches[2]
   if((Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -ne $Matches[1]){throw "checksum $path"}
 }
 Invoke-CheckedTool cargo fmt --all '--' --check
 Invoke-CheckedTool cargo fmt --manifest-path hardware/xiao-s3/Cargo.toml '--' --check
 Invoke-CheckedTool cargo test --offline --locked --manifest-path hardware/xiao-s3/Cargo.toml --lib --target-dir target/board-tests
 Invoke-CheckedTool cargo build --offline --locked --manifest-path hardware/xiao-s3/Cargo.toml --lib --target-dir target/board-tests --target wasm32-unknown-unknown
 Invoke-CheckedTool cargo clippy --workspace --locked --offline --all-targets '--' -D warnings
 Invoke-CheckedTool cargo test --workspace --locked --offline --release
 Invoke-CheckedTool rustc --edition 2024 --test listen/tools/stellar_light.rs -o target/test-stellar-light.exe
 Invoke-CheckedTool ./target/test-stellar-light.exe
 Invoke-CheckedTool cargo build --locked --offline --release -p observatory -p obs-listen
 Invoke-CheckedTool cargo build --locked --offline --release -p observatory -p obs-listen --lib --target wasm32-unknown-unknown
 foreach($platform in 'nodejs','web'){
  Invoke-CheckedTool wasm-bindgen target/wasm32-unknown-unknown/release/listen_globe.wasm --out-dir "dist/$platform" --out-name listen_globe --target $platform
  Invoke-CheckedTool wasm-bindgen target/wasm32-unknown-unknown/release/observatory_engine.wasm --out-dir "dist/$platform" --out-name observatory --target $platform
 }
 Invoke-CheckedTool ./target/release/observatory.exe web --lang $Language
 Invoke-CheckedTool node verify/parity.cjs
 $pin=(Select-String -Path formal/lakefile.toml -Pattern '^rev = "(.+)"').Matches[0].Groups[1].Value
 $local=$Packages -ne ''
 if(!$local){$Packages='formal/.lake/packages'}
 if((git -C "$Packages/mathlib" rev-parse HEAD) -ne $pin){throw 'mathlib revision'}
 if($local){
   $env:LEAN_PATH=(Get-ChildItem "$Packages/*/.lake/build/lib/lean" -Directory).FullName -join [IO.Path]::PathSeparator
   Invoke-CheckedTool $Lean '-DwarningAsError=true' formal/Observatory.lean
 }else{
   Push-Location formal
   try {Invoke-CheckedTool lake env lean '-DwarningAsError=true' Observatory.lean}finally{Pop-Location}
 }
}finally{
 $env:LEAN_PATH=$previous
 Pop-Location
}
