//! Board speciic initialization
use crate::hardware::display;
use core::{mem, slice};
use stm32_fmc::devices::is42s32400f_6;
use stm32f4xx_hal::{
    fmc::FmcExt as _,
    gpio::{Input, PD0, PG0, PG1, PG4, PG5, PG8, PG15, Pin, alt::fmc as alt, gpioe, gpiof, gpioi},
    pac::{FMC, QUADSPI},
    rcc::Rcc,
    timer::SysDelay,
};

/// Configure pins for the FMC controller
macro_rules! fmc_pins {
    ($($alt:ident: $pin:expr,)*) => {
        (
            $(
                alt::$alt::from($pin.internal_pull_up(true))
            ),*
        )
    };
}

pub struct SDRamConfig {
    pub gpiof: gpiof::Parts,
    pub pg0: PG0,
    pub pg1: PG1,
    pub pg4: PG4,
    pub pg5: PG5,
    pub pg8: PG8,
    pub pg15: PG15,
    pub pd0: PD0,
    pub pd1: Pin<'D', 1, Input>,
    pub pd8: Pin<'D', 8, Input>,
    pub pd9: Pin<'D', 9, Input>,
    pub pd10: Pin<'D', 10, Input>,
    pub pd14: Pin<'D', 14, Input>,
    pub pd15: Pin<'D', 15, Input>,
    pub gpioe: gpioe::Parts,
    pub gpioi: gpioi::Parts,
    pub pc0: Pin<'C', 0, Input>,
    pub ph2: Pin<'H', 2, Input>,
    pub ph3: Pin<'H', 3, Input>,
    pub ph8: Pin<'H', 8, Input>,
    pub ph9: Pin<'H', 9, Input>,
    pub ph10: Pin<'H', 10, Input>,
    pub ph11: Pin<'H', 11, Input>,
    pub ph12: Pin<'H', 12, Input>,
    pub ph13: Pin<'H', 13, Input>,
    pub ph14: Pin<'H', 14, Input>,
    pub ph15: Pin<'H', 15, Input>,
}

pub fn init_sdram(rcc: &mut Rcc, fmc: FMC, delay: &mut SysDelay, config: SDRamConfig) {
    // Enable FMC clock
    rcc.ahb3enr().modify(|_, w| w.fmcen().set_bit());

    let SDRamConfig {
        gpiof,
        pg0,
        pg1,
        pg4,
        pg5,
        pg8,
        pg15,
        pd0,
        pd1,
        pd8,
        pd9,
        pd10,
        pd14,
        pd15,
        gpioe,
        gpioi,
        pc0,
        ph2,
        ph3,
        ph8,
        ph9,
        ph10,
        ph11,
        ph12,
        ph13,
        ph14,
        ph15,
    } = config;

    // Configure SDRAM pins (depends on your specific board)
    #[rustfmt::skip]
        let pins = fmc_pins! {
            A0: gpiof.pf0, A1: gpiof.pf1, A2: gpiof.pf2, A3: gpiof.pf3,
            A4: gpiof.pf4, A5: gpiof.pf5, A6: gpiof.pf12, A7: gpiof.pf13,
            A8: gpiof.pf14, A9: gpiof.pf15, A10: pg0, A11: pg1,
            Ba0: pg4, Ba1: pg5,
            D0: pd14, D1: pd15, D2: pd0, D3: pd1,
            D4: gpioe.pe7, D5: gpioe.pe8, D6: gpioe.pe9, D7: gpioe.pe10,
            D8: gpioe.pe11, D9: gpioe.pe12, D10: gpioe.pe13, D11: gpioe.pe14,
            D12: gpioe.pe15, D13: pd8, D14: pd9, D15: pd10,
            D16: ph8, D17: ph9, D18: ph10, D19: ph11,
            D20: ph12, D21: ph13, D22: ph14, D23: ph15,
            D24: gpioi.pi0, D25: gpioi.pi1, D26: gpioi.pi2, D27: gpioi.pi3,
            D28: gpioi.pi6, D29: gpioi.pi7, D30: gpioi.pi9, D31: gpioi.pi10,
            Nbl0: gpioe.pe0, Nbl1: gpioe.pe1, Nbl2: gpioi.pi4, Nbl3: gpioi.pi5,
            Sdcke0: ph2, Sdclk: pg8,
            Sdncas: pg15, Sdne0: ph3,
            Sdnras: gpiof.pf11, Sdnwe: pc0,
        };

    defmt::info!("Initializing SDRAM...\r");

    let mut sdram = fmc.sdram(pins, is42s32400f_6::Is42s32400f6 {}, &rcc.clocks);
    let _ram_ptr: *mut u32 = sdram.init(delay);

    // let len_bytes = 16 * 1024 * 1024;
    // let seed: u32 = 0x8675309D;
    // defmt::info!("Testing SDRAM...\r");

    // After initialization, clear the framebuffer
    unsafe {
        // use addr_of_mut! to get a raw pointer,
        // then dereference it to get a mutable reference within the unsafe block,
        // then fill the framebuffer with zeros
        let fb = &mut *core::ptr::addr_of_mut!(display::FRAMEBUFFER);
        fb.fill(0);
    }
}

pub fn init_qspi(rcc: &mut Rcc, qspi: QUADSPI) -> QUADSPI {
    // Enable QSPI clock
    rcc.ahb3enr().modify(|_, w| w.qspien().set_bit());

    // Configure QSPI pins (depends on your specific board)

    // Initialize QSPI in memory-mapped mode
    // (This depends on your specific flash chip)

    qspi
}

// test ram with a given seed using xor shift
pub fn test_sdram(ram_ptr: *mut u32, len_bytes: usize, seed: u32) {
    /// A psuedo-random pattern generator
    struct XorShift32 {
        seed: u32,
    }

    impl XorShift32 {
        fn new(seed: u32) -> Self {
            XorShift32 { seed }
        }

        fn next(&mut self) -> u32 {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            self.seed
        }
    }

    let len_words = len_bytes / mem::size_of::<u32>();
    let ram = unsafe { slice::from_raw_parts_mut(ram_ptr, len_words) };

    defmt::info!("Testing SDRAM with seed {:X}...\r", seed);

    let mut pattern = XorShift32::new(seed);

    // write our pattern
    for (addr, res) in ram.iter_mut().enumerate().take(len_words) {
        let val = pattern.next();

        if (addr & 0x1ffff) == 0 {
            defmt::info!("Write: {:X} <- {:X}\r", (ram_ptr as usize) + addr, val);
        }

        *res = val;
    }

    // read back pattern
    pattern = XorShift32::new(seed);
    for (addr, &res) in ram.iter().enumerate().take(len_words) {
        let val = pattern.next();

        if (addr & 0x1ffff) == 0 {
            defmt::info!("Read:  {:X} -> {:X}\r", (ram_ptr as usize) + addr, val);
        }

        if res != val {
            defmt::info!(
                "Error: {:X} -> {:X} != {:X}\r",
                (ram_ptr as usize) + addr,
                val,
                res
            );
            break;
        }
    }

    defmt::info!("SDRAM test completed.\r");
}
