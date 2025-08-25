#![no_std]
#![no_main]
#![feature(offset_of)] // offset_of!マクロが使いたい

use core::arch::asm;
use core::mem::offset_of;
use core::mem::size_of;
use core::ptr::null_mut;

type EfiVoid = u8;
type EfiHandle = u64;
type Result<T> = core::result::Result<T, &'static str>; 

/// GUIDのひな型
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct EfiGuid {
    pub data0: u32, // 4 * 8 bit = 4B
    pub data1: u16, // 2 * 8 bit = 2B
    pub data2: u16,
    pub data3: [u8; 8],// 64bit!
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[must_use]
#[repr(u64)] // C言語だと引数つきのenum型は扱えないので，これも引数は同じだけ．
enum EfiStatus {
    Success = 0,
}


/// GUIDからプロトコルを検索する関数 `locate_protocol()`のアドレスは
/// このEFI Boot Service Table の中に書かれている．
#[repr(C)]
struct EfiBootServiceTable {
    _reserved0: [u64; 40],
    locate_protocol: extern "win64" fn( // 君はGUIDからプロトコルを検索してくれるんだね．
        protocol: *const EfiGuid, // ただの1Byte整数
        registration: *const EfiVoid,
        interface: *mut *mut EfiVoid,
    ) -> EfiStatus,
}

const _: () = assert!(offset_of!(EfiBootServiceTable, locate_protocol) == 320);

/// https://uefi.org/specs/UEFI/2.10/04_EFI_System_Table.html#efi-boot-services-table
#[repr(C)]
struct EfiSystemTable {
    _reserved0: [u64; 12], // 64bit * 12 = 4*16*12 = 16*12 B
    pub boot_services: &'static EfiBootServiceTable,
}

const _: () = assert!(offset_of!(EfiSystemTable, boot_services) == 96);
/// BEGIN{EFI_GRAPHICS_OUTPUT_PROTOCOL} ------------------------------------------------------------------------------------------------------

/// https://uefi.org/specs/UEFI/2.10/12_Protocols_Console_Support.html#efi-graphics-output-protocol
const EFI_GRAPHICS_OUTPUT_PROTOCOL_GUID: EfiGuid = EfiGuid {
    data0: 0x9042a9de,
    data1: 0x23dc,
    data2: 0x4a38,
    data3: [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
};

/// mode: 「現在利用中の画面モード」に対応する情報が格納された構造体（EfiGraphicsOutputProtocolMode）へのポインタを保持する
#[repr(C)]
#[derive(Debug)]
struct EfiGraphicsOutputProtocol<'a> {
    reserved: [u64; 3],
    pub mode: &'a EfiGraphicsOutputProtocolMode<'a>, // modeへの参照はこのEfiGraphicsOutputProtocolより長生きしなければならない．
}

/// 「現在利用中の画面モード」に対応する情報が格納された構造体
/// frame_buffer: 画面に表示されるピクセルの情報が並んだメモリ領域
#[repr(C)]
#[derive(Debug)]
struct EfiGraphicsOutputProtocolMode<'a> {
    pub max_mode: u32,
    pub mode: u32,
    pub info: &'a EfiGraphicsOutputProtocolPixelInfo,
    pub size_of_info: u64,
    pub frame_buffer_base: usize, // frame_buffer の開始アドレス（base）
    pub frame_buffer_size: usize, // frame_buffer のバイト単位の大きさ（size）
}
#[repr(C)]
#[derive(Debug)]
struct EfiGraphicsOutputProtocolPixelInfo{
    version: u32,
    pub vertical_resolusion: u32,
    pub horizontal_resolusion: u32,
    _padding0: [u32; 5],
    pub pixels_per_scan_line: u32,
}

const _: () = assert!(size_of::<EfiGraphicsOutputProtocolPixelInfo>() == 36);

/// END {EFI_GRAPHICS_OUTPUT_PROTOCOL} -----------------------------------------------------------------------------------------

fn locate_graphic_protocol<'a>(
    efi_system_table: &EfiSystemTable
) -> Result<&'a EfiGraphicsOutputProtocol<'a>> {
    // 
    let mut graphics_output_protocol = null_mut::<EfiGraphicsOutputProtocol>();
    // GUIDからプロトコルを検索
    let status = (efi_system_table.boot_services.locate_protocol)(
        &EFI_GRAPHICS_OUTPUT_PROTOCOL_GUID, // 検索したいプロトコルのGUIDへのポインタ
        null_mut::<EfiVoid>(),// 今回は使わないので可変null
        &mut graphics_output_protocol as *mut *mut EfiGraphicsOutputProtocol as *mut *mut EfiVoid,
    );
    // &mut *mut EfiGraphicsOutputProtocol -> *mut *mut EfiGraphicsOutputProtocolへのキャスト
    if status != EfiStatus::Success {
        return Err("Failed to locate graphics output protocol");
    }

    Ok(unsafe { &*graphics_output_protocol }) 
}

pub fn hlt() {
    unsafe { asm!("hlt") }
}

#[no_mangle]
fn efi_main(_image_handle: EfiHandle, efi_system_table: &EfiSystemTable) {
    let efi_graphics_output_protocol = locate_graphic_protocol(efi_system_table).unwrap(); // locate_graphic_protocol(..)はあるものと仮定

    // get (addr, size) of framebuffer
    let vram_addr = efi_graphics_output_protocol.mode.frame_buffer_base;
    let vram_byte_size = efi_graphics_output_protocol.mode.frame_buffer_size;
    // restore frame_buffer: [u32] from its addr and size
    let vram = unsafe {
        // Caution!: This operates directlly VRAM through a raw pointer of it!
        slice::from_raw_parts_mut(
            vram_addr as *mut u32,
            vram_byte_size / size_of::<u32>()
        )
    };
    // paint white all the pixels in frame_buffer.
    for e in vram {
        *e = 0xffffff;
    }
    // println!("Hello, world!");
    // sleep...
    loop {
        hlt()
    }
}

/// vram : Video RAM = modern types of video memory
/// originally "VRAM" refers to a type of dual-ported RAM derived from DRAM (dynamic RAM)
/// during mid-1980s and mid-1990s, used to store the framebuffer in graphics card.
/// dual-ports: one for the CPU and one for the video display controller (VDC)
/// origial one phased out and then, today, the term "VRAM" can refer to modern types of video memory as well

use core::{panic::PanicInfo, slice};

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        hlt()
    }
}
