# Embed on device
embed:
  DEFMT_LOG=info cargo embed --bin uart-qr-code-reader --release --target thumbv7em-none-eabihf

check:
  cargo check --bin uart-qr-code-reader --target thumbv7em-none-eabihf

# Simulator
sim:
  cargo run --bin simulator --features simulator
