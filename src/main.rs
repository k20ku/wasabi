#![no_std]
#![no_main]
#![feature(offset_of)] // offset_of!マクロが使いたい

use core::arch::asm;
use core::cmp::min;
use core::mem::offset_of;
use core::mem::size_of;
use core::panic::PanicInfo;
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
    pub data3: [u8; 8], // 64bit!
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
    locate_protocol: extern "win64" fn(
        // 君はGUIDからプロトコルを検索してくれるんだね．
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

// https://uefi.org/specs/UEFI/2.10/12_Protocols_Console_Support.html#graphics-output-protocol:~:text=physical%20frame%20buffer.-,PixelFormatMax,-Valid%20EFI_GRAPHICS_PIXEL_FORMAT%20enum
#[repr(C)]
#[derive(Debug)]
struct EfiGraphicsOutputProtocolPixelInfo {
    version: u32,
    pub horizontal_resolusion: u32,
    pub vertical_resolusion: u32,
    _padding0: [u32; 5],
    pub pixels_per_scan_line: u32,
}

const _: () = assert!(size_of::<EfiGraphicsOutputProtocolPixelInfo>() == 36);

/// END {EFI_GRAPHICS_OUTPUT_PROTOCOL} -----------------------------------------------------------------------------------------

fn locate_graphic_protocol<'a>(
    efi_system_table: &EfiSystemTable,
) -> Result<&'a EfiGraphicsOutputProtocol<'a>> {
    //
    let mut graphics_output_protocol = null_mut::<EfiGraphicsOutputProtocol>();
    // GUIDからプロトコルを検索
    let status = (efi_system_table.boot_services.locate_protocol)(
        &EFI_GRAPHICS_OUTPUT_PROTOCOL_GUID, // 検索したいプロトコルのGUIDへのポインタ
        null_mut::<EfiVoid>(),              // 今回は使わないので可変null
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
    let mut vram = init_vram(efi_system_table).expect("init_vram failed");
    let vw = vram.width;
    let vh = vram.height;
    fill_rect(&mut vram, 0x000000, 0, 0, vw, vh).expect("fill_rect failed!");
    fill_rect(&mut vram, 0xff0000, 32, 32, 32, 32).expect("fill_rect failed!");
    fill_rect(&mut vram, 0x00ff00, 64, 64, 64, 64).expect("fill_rect failed!");
    fill_rect(&mut vram, 0x0000ff, 64 * 2, 64 * 2, 64 * 2, 64 * 2)
    .expect("fill_rect failed!");

    for i in 0..256 {
        let _ = draw_point(&mut vram, 0x010101 * i as u32, i, i);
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

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        hlt()
    }
}

/// abstract the 1-dim vram to the 2-dim image.
/// ## Diagram
/// ```
/// 1-dim vram
/// (| | | |....| | |)
/// -> (to)
/// 2-dim image
/// (
/// | | | ... | | |
/// | | | ... | | |
/// ...
/// | | | ... | | |
/// )
/// ```
trait Bitmap {
    fn bytes_per_pixel(&self) -> i64; // ピクセル自体は何byteか (|++...++|)
    fn pixels_per_line(&self) -> i64; // 一行にいくつピクセルが並んでるか (| | |...| | |)
    fn width(&self) -> i64;
    fn height(&self) -> i64;
    fn buf_mut(&mut self) -> *mut u8;
    /// # Safety
    ///
    /// Returned pointer is valid as log as the given coordinates are valid
    /// which means that passing is_in_*_range tests.
    unsafe fn unchecked_pixel_at_mut(&mut self, x: i64, y: i64) -> *mut u32 {
        //
        // (y(縦) * | | .. | | + x(横)) * (|++...++|)
        //
        self.buf_mut().add(
            ((y * self.pixels_per_line() + x) * self.bytes_per_pixel() )
             as usize, 
        ) as *mut u32
    }
    fn pixel_at_mut(&mut self, x: i64, y: i64) -> Option<&mut u32> {
        if self.is_in_x_range(x) && self.is_in_y_range(y) {
            // SAFETY: (x, y) is always validated by checkes above.
            unsafe { Some(&mut *(self.unchecked_pixel_at_mut(x, y))) }
        } else {
            None
        }
    }
    fn is_in_x_range(&self, px: i64) -> bool {
        0 <= px && px < min(self.width(), self.pixels_per_line())
    }
    fn is_in_y_range(&self, py: i64) -> bool {
        0 <= py && py < self.height()
    }
}

#[derive(Clone, Copy)]
struct VramBufferInfo {
    buf: *mut u8,
    width: i64,
    height: i64,
    pixels_per_line: i64,
}

impl Bitmap for VramBufferInfo {
    fn bytes_per_pixel(&self) -> i64 {
        4
    }
    fn pixels_per_line(&self) -> i64 {
        self.pixels_per_line
    }
    fn width(&self) -> i64 {
        self.width
    }
    fn height(&self) -> i64 {
        self.height
    }
    fn buf_mut(&mut self) -> *mut u8 {
        self.buf
    }
}
fn init_vram(efi_system_table: &EfiSystemTable) -> Result<VramBufferInfo> {
    let gp = locate_graphic_protocol(efi_system_table)?;
    Ok(VramBufferInfo {
        buf: gp.mode.frame_buffer_base as *mut u8,
        width: gp.mode.info.horizontal_resolusion as i64, // UEFIのGPがu32固定なので安全性のため高レイヤーではアップキャスト
        height: gp.mode.info.vertical_resolusion as i64,
        pixels_per_line: gp.mode.info.pixels_per_scan_line as i64,
        // pixcels_per_line: 700,
    })
}

/// # Safety
/// 
/// (x, y) must be a valid point in the buf
unsafe fn unchecked_draw_point<T: Bitmap>(
    buf :&mut T,
    color: u32,
    x: i64, y: i64,
) {
    *buf.unchecked_pixel_at_mut(x, y) = color;
}

fn draw_point<T: Bitmap>(
    buf: &mut T,
    color: u32,
    x: i64, y: i64,
) -> Result<()> {
    *(buf.pixel_at_mut(x, y).ok_or("pixel point is Out of Range!")?) = color;
    Ok(())
}

fn fill_rect<T: Bitmap>(
    buf :&mut T,
    color: u32,
    px: i64, py: i64,
    w: i64, h: i64,
) -> Result<()> {
    if !buf.is_in_x_range(px) || !buf.is_in_y_range(py)
        || !buf.is_in_x_range(px + w - 1) || !buf.is_in_y_range(py + h - 1)
    {
        return Err("view_rect: Out of Range")
    }
    for y in py..py + h {
        for x in px..px + w {
            unsafe {
                unchecked_draw_point(buf, color, x, y);
            }
        }
    }
    Ok(())
}