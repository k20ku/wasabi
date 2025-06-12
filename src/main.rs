#![no_std]
#![no_main]
#![feature(offset_of)]

use core::mem::offset_of;
use core::mem::size_of;

#[no_mangle]
fn efi_main(_image_handle: EfiHandle, efi_system_table: &EFISystemTable) {
    // 
    let efi_graphics_output_protocol = locate_graphic_protocol(efi_system_table).unwrap(); // locate_graphic_protocol(..)はあるものと仮定

    // get (addr, size) of framebuffer
    let vram_addr = efi_graphics_output_protocol.mode.frame_buffer_base;
    let vram_byte_size = efi_graphics_output_protocol.mode.frame_buffer_size;
    // restore frame_buffer: [u32] from its addr and size
    let vram = unsafe {
        // Caution!: This operates directlly VRAM through a raw pointer of it!
        slice::from_raw_parts_mut(vram_addr as *mut u32, vram_byte_size / size_of::<u32>())
    };
    // paint white all the pixels in frame_buffer.
    for e in vram {
        *e = 0xffffff;
    }
    // println!("Hello, world!");
    // sleep...
    loop {}
}

/// vram : Video RAM = modern types of video memory
/// originally "VRAM" refers to a type of dual-ported RAM derived from DRAM (dynamic RAM)
/// during mid-1980s and mid-1990s, used to store the framebuffer in graphics card.
/// dual-ports: one for the CPU and one for the video display controller (VDC)
/// origial one phased out and then, today, the term "VRAM" can refer to modern types of video memory as well

use core::{panic::PanicInfo, slice};

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}