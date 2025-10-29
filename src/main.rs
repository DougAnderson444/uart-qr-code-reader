#![no_main]
#![no_std]

use defmt_rtt as _;
use panic_probe as _;

use stm32f4xx_hal::{
    gpio::{gpioa, gpiob, gpioc, gpiod, gpiog, gpioh},
    i2c::I2c,
    pac::{CorePeripherals, I2C1, Peripherals, SCB},
    prelude::*,
    rcc::Config,
    serial::{self, Serial},
    timer::SysDelay,
};

#[cortex_m_rt::entry]
fn main() -> ! {
    defmt::info!("Hello, world!");

    let dp = Peripherals::take().unwrap();
    let cp = CorePeripherals::take().unwrap();

    let hse_freq = 8.MHz();
    let mut rcc = dp
        .RCC
        .freeze(Config::hse(hse_freq).pclk2(32.MHz()).sysclk(180.MHz()));
    let clocks = rcc.clocks;
    let mut delay = cp.SYST.delay(&clocks);

    let gpiog::Parts { pg9, pg14, .. } = dp.GPIOG.split(&mut rcc);

    // USART6 TX: PG14 (AF8), RX: PG9 (AF8)
    let tx = pg14.into_alternate::<8>();
    let rx = pg9.into_alternate::<8>();

    let serial = serial::Serial::new(
        dp.USART6,
        (tx, rx),
        serial::Config::default().baudrate(115_200.bps()),
        &mut rcc,
    )
    .unwrap();

    let (mut tx, mut rx) = serial.split();

    let test_byte: u8 = 0x55;
    defmt::info!("Sending test byte: {=u8}", test_byte);

    // Send the byte
    nb::block!(tx.write(test_byte)).unwrap();

    // Receive the byte
    let received = nb::block!(rx.read()).unwrap();
    defmt::info!("Received byte: {=u8}", received);

    if received == test_byte {
        defmt::info!("UART loopback test passed!");
    } else {
        defmt::error!("UART loopback test failed!");
    }

    loop {}
}
