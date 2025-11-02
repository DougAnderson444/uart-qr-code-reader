# Embed on device
embed:
  DEFMT_LOG=info cargo embed --bin try-uart --release --target thumbv7em-none-eabihf

check:
  cargo check --bin try-uart --target thumbv7em-none-eabihf

# Simulator
sim:
  cargo run --bin simulator --features simulator
