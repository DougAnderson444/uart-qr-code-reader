//! Assign a global allocator for dynamic memory allocation in a no_std environment.

use embedded_alloc::LlffHeap as Heap;

#[global_allocator]
static HEAP: Heap = Heap::empty();

#[cortex_m_rt::entry]
fn main() -> ! {
    // Initialize the allocator BEFORE you use it
    {
        use core::mem::MaybeUninit;
        const HEAP_SIZE: usize = 1024;
        static mut HEAP_MEM: [MaybeUninit<u8>; HEAP_SIZE] = [MaybeUninit::uninit(); HEAP_SIZE];
        let ptr = core::ptr::addr_of_mut!(HEAP_MEM) as usize;
        unsafe { HEAP.init(ptr, HEAP_SIZE) }
    }
}
