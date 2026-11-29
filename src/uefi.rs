use crate::graphics::draw_font_fg;
use crate::graphics::Bitmap;
use crate::result::Result;
use core::fmt;
use core::mem::offset_of;
use core::mem::size_of;
use core::ptr::null_mut;

type EfiVoid = u8;
pub type EfiHandle = u64;

/// GUID wrapper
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
pub enum EfiStatus {
    Success = 0,
}

/// https://uefi.org/specs/UEFI/2.10/04_EFI_System_Table.html#efi-boot-services-table
#[repr(C)]
pub struct EfiSystemTable {
    _reserved0: [u64; 12],
    boot_services: &'static EfiBootServiceTable,
}

const _: () = assert!(offset_of!(EfiSystemTable, boot_services) == 96);

impl EfiSystemTable {
    pub fn boot_services(&self) -> &EfiBootServiceTable {
        self.boot_services
    }
}

/// [04_EFI_System_Table efi-boot-services](https://uefi.org/specs/UEFI/2.10/04_EFI_System_Table.html#efi-boot-services)
#[repr(C)]
pub struct EfiBootServiceTable {
    _reserved0: [u64; 7], // Hdr(3)+(function pointer)(1) * 4
    // https://uefi.org/specs/UEFI/2.10/07_Services_Boot_Services.html#efi-boot-services-getmemorymap
    get_memory_map: extern "win64" fn(
        // IN OUT UINTN
        memory_map_size: *mut usize,
        // OUT EFI_MEMORY_DESCRIPTOR
        memory_map: *mut u8,
        // OUT UINTN
        map_key: *mut usize, // OUT UINTN
        descriptor_size: *mut usize,
        // OUT UINT32
        descripter_version: *mut u32,
    ) -> EfiStatus,
    _reserved1: [u64; 21],
    /// https://uefi.org/specs/UEFI/2.11/07_Services_Boot_Services.html#efi-boot-services-exitbootservices
    ///
    /// ```c
    /// EFI_STATUS
    /// (EFIAPI *EFI_EXIT_BOOT_SERVICES) (
    ///     IN EFI_HANDLE                       ImageHandle,
    ///     IN UINTN                            MapKey
    ///     );
    /// ```
    exit_boot_services: extern "win64" fn(
        image_handle: EfiHandle, // IN
        map_key: usize,          // IN
    ) -> EfiStatus,
    _reserved4: [u64; 10],
    /// https://uefi.org/specs/UEFI/2.11/07_Services_Boot_Services.html#efi-boot-services-locateprotocol
    ///
    /// ```c
    /// typedef
    /// EFI_STATUS
    /// (EFIAPI *EFI_LOCATE_PROTOCOL) (
    ///   IN EFI_GUID                            *Protocol,
    ///   IN VOID                                *Registration OPTIONAL,
    ///   OUT VOID                               **Interface
    /// );
    /// ```
    locate_protocol: extern "win64" fn(
        // search for the protocol from GUID
        protocol: *const EfiGuid,
        registration: *const EfiVoid,
        interface: *mut *mut EfiVoid,
    ) -> EfiStatus,
}

const _: () = assert!(offset_of!(EfiBootServiceTable, get_memory_map) == 56);
const _: () = assert!(offset_of!(EfiBootServiceTable, exit_boot_services) == 232);
const _: () = assert!(offset_of!(EfiBootServiceTable, locate_protocol) == 320);

impl EfiBootServiceTable {
    pub fn get_memory_map(&self, map: &mut MemoryMapHolder) -> EfiStatus {
        (self.get_memory_map)(
            &mut map.memory_map_size,
            map.memory_map_buffer.as_mut_ptr(),
            &mut map.map_key,
            &mut map.descripter_size,
            &mut map.descripter_version,
        )
    }
}

/// ```c
/// typedef struct {
///  UINT32                     Type;
///  EFI_PHYSICAL_ADDRESS       PhysicalStart;
///  EFI_VIRTUAL_ADDRESS        VirtualStart;
///  UINT64                     NumberOfPages;
///  UINT64                     Attribute;
/// } EFI_MEMORY_DESCRIPTOR;
/// ```
#[repr(C)]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct EfiMemoryDescripter {
    memory_type: EfiMemoryType,
    physical_start: u64,
    virtual_start: u64,
    number_of_pages: u64,
    attribute: u64,
}

impl EfiMemoryDescripter {
    pub fn memory_type(&self) -> EfiMemoryType {
        self.memory_type
    }
    pub fn number_of_pages(&self) -> u64 {
        self.number_of_pages
    }
}

/// ```c
/// // These type values are discussed in Memory Type Usage before ExitBootServices()  and  Memory Type Usage after ExitBootServices().
/// typedef enum {
///    EfiReservedMemoryType,
///    EfiLoaderCode,
///    EfiLoaderData,
///    EfiBootServicesCode,
///    EfiBootServicesData,
///    EfiRuntimeServicesCode,
///    EfiRuntimeServicesData,
///    EfiConventionalMemory,
///    EfiUnusableMemory,
///    EfiACPIReclaimMemory,
///    EfiACPIMemoryNVS,
///    EfiMemoryMappedIO,
///    EfiMemoryMappedIOPortSpace,
///    EfiPalCode,
///    EfiPersistentMemory,
///    EfiUnacceptedMemoryType,
///    EfiMaxMemoryType
/// } EFI_MEMORY_TYPE;
///
/// typedef UINT64 EFI_PHYSICAL_ADDRESS;
/// ```
#[repr(u32)]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum EfiMemoryType {
    RESERVED = 0,
    LOADER_CODE,
    LOADER_DATA,
    BOOT_SERVICES_CODE,
    BOOT_SERVICES_DATA,
    RUNTIME_SERVICES_CODE,
    RUNTIME_SERVICES_DATA,
    CONVENTIONAL_MEMORY,
    UNUSABLE_MEMORY,
    ACPI_RECLAIM_MEMORY,
    ACPI_MEMORY_NVS,
    MEMORY_MAPPED_IO,
    MEMORY_MAPPED_IO_PORT_SPACE,
    PAL_CODE,
    PERSISTENT_MEMORY,
    UNACCEPTED_MEMORY_TYPE,
    MAX_MEMORY_TYPE,
}

const MEMORY_MAP_BUFFER_SIZE: usize = 0x8000;

pub struct MemoryMapHolder {
    memory_map_buffer: [u8; MEMORY_MAP_BUFFER_SIZE],
    memory_map_size: usize,
    map_key: usize,
    descripter_size: usize,
    descripter_version: u32,
}

impl MemoryMapHolder {
    pub fn new() -> MemoryMapHolder {
        MemoryMapHolder {
            memory_map_buffer: [0; MEMORY_MAP_BUFFER_SIZE],
            memory_map_size: MEMORY_MAP_BUFFER_SIZE,
            map_key: 0,
            descripter_size: 0,
            descripter_version: 0,
        }
    }
    pub fn iter(&self) -> MemoryMapIterator {
        MemoryMapIterator {
            map: self,
            offset: 0,
        }
    }
}

impl Default for MemoryMapHolder {
    fn default() -> Self {
        Self::new()
    }
}

pub struct MemoryMapIterator<'a> {
    map: &'a MemoryMapHolder,
    offset: usize,
}

impl<'a> Iterator for MemoryMapIterator<'a> {
    type Item = &'a EfiMemoryDescripter;
    fn next(&mut self) -> Option<Self::Item> {
        if self.offset >= self.map.memory_map_size {
            None
        } else {
            let e = unsafe {
                &*(self.map.memory_map_buffer.as_ptr().add(self.offset)
                    as *const EfiMemoryDescripter)
            };
            self.offset += self.map.descripter_size;
            Some(e)
        }
    }
}

pub fn exit_from_efi_boot_services(
    image_handle: EfiHandle,
    efi_system_table: &EfiSystemTable,
    memory_map: &mut MemoryMapHolder,
) {
    loop {
        let status = efi_system_table.boot_services.get_memory_map(memory_map);
        assert_eq!(status, EfiStatus::Success);
        let status =
            (efi_system_table.boot_services.exit_boot_services)(image_handle, memory_map.map_key);
        if status == EfiStatus::Success {
            break;
        }
    }
}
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

pub fn init_vram(efi_system_table: &EfiSystemTable) -> Result<VramBufferInfo> {
    let gp = locate_graphic_protocol(efi_system_table)?;
    Ok(VramBufferInfo {
        buf: gp.mode.frame_buffer_base as *mut u8,
        width: gp.mode.info.horizontal_resolusion as i64,
        height: gp.mode.info.vertical_resolusion as i64,
        pixels_per_line: gp.mode.info.pixels_per_scan_line as i64,
    })
}

pub struct VramTextWriter<'a> {
    vram: &'a mut VramBufferInfo,
    cursor_x: i64,
    cursor_y: i64,
}

impl<'a> VramTextWriter<'a> {
    pub fn new(vram: &'a mut VramBufferInfo) -> Self {
        Self {
            vram,
            cursor_x: 0,
            cursor_y: 0,
        }
    }
}

impl fmt::Write for VramTextWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            if c == '\n' {
                self.cursor_y += 16;
                self.cursor_x = 0;
                continue;
            }
            draw_font_fg(self.vram, self.cursor_x, self.cursor_y, 0xffffff, c);
            self.cursor_x += 8;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub struct VramBufferInfo {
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
