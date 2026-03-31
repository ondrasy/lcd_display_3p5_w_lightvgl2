//! This example shows how to use SPI (Serial Peripheral Interface) in the RP2350 chip.
//!
//! Example written for a display using the ST7789 chip. Possibly the Waveshare Pico-ResTouch
//! (https://www.waveshare.com/wiki/Pico-ResTouch-LCD-2.8)

#![no_std]
#![no_main]

use core::cell::RefCell;
use core::ffi::c_void;
use core::fmt::Write;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

use defmt::{debug, info, panic, unwrap};
use display_interface_spi::SPIInterface;
use embassy_embedded_hal::shared_bus::blocking::spi::SpiDeviceWithConfig;
use embassy_executor::Spawner;
use embassy_rp::gpio::{Level, Output};
use embassy_rp::i2c;
use embassy_rp::spi;
use embassy_rp::spi::{Blocking, Spi};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_time::{Delay, Duration, Instant, Ticker, Timer};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::{FONT_7X13, FONT_10X20};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics_core::pixelcolor::raw::RawU16;

use mipidsi::Builder;
use mipidsi::models::ST7796;
use mipidsi::options::{ColorInversion, ColorOrder, Orientation, Rotation};
use {defmt_rtt as _, panic_probe as _};

use embedded_alloc::Heap;

use static_cell::StaticCell;

use no_std_strings::{str_format, str64};

//use core::mem::zeroed;
//use lvgl::sys::*;

use lightvgl_sys::{self as lvs, lv_indev_type_t_LV_INDEV_TYPE_POINTER, lv_obj_align_to}; //, lv_display_create};

// #[global_allocator]
// static HEAP: Heap = Heap::empty();

// unsafe fn init_heap() {
//     const HEAP_SIZE: usize = 64 * 1024;

//     static mut HEAP_MEM: [MaybeUninit<u8>; HEAP_SIZE] = [MaybeUninit::uninit(); HEAP_SIZE];

//     let ptr = addr_of_mut!(HEAP_MEM) as *mut u8;
//     unsafe {
//         HEAP.init(ptr as usize, HEAP_SIZE);
//     }
// }

const DISPLAY_FREQ: u32 = 64_000_000;
const TOUCH_FREQ: u32 = 100_000;

const DISP_WIDTH: u32 = 480;
const DISP_HEIGHT: u32 = 320;
const DISP_DRAW_BUFFER_HEIGHT: u32 = 32;

use ft6336u_driver::FT6336U;

#[embassy_executor::task]
async fn lvgl_tick_task() {
    //  let mut ticker = Ticker::every(Duration::from_millis(10));
    // loop {

    //   //  info!("lvgl_tick_task sleep");
    //     //   ticker.next().await;
    //     Timer::after(Duration::from_millis(1)).await;
    //   //  info!("lvgl_tick_task wake up");

    //     unsafe {
    //         lvgl::sys::lv_tick_inc(1);
    //     }

    // }
}

#[embassy_executor::task]
async fn lvgl_task() {
    let mut ticker = Ticker::every(Duration::from_millis(10));
    loop {
        //    info!("lvgl_task sleep");
        ticker.next().await;
        //  Timer::after(Duration::from_millis(50)).await;
        //    info!("lvgl_task wake up");

        //lvgl::task_handler();

        unsafe {
            lvs::lv_tick_inc(10);
            lvs::lv_timer_handler();
        }
    }
}

type MyDisplayType<'a> = mipidsi::Display<
    SPIInterface<
        SpiDeviceWithConfig<
            'a,
            NoopRawMutex,
            Spi<'a, embassy_rp::peripherals::SPI1, Blocking>,
            Output<'a>,
        >,
        Output<'a>,
    >,
    ST7796,
    Output<'a>,
>;

static mut DISPLAY: *mut () = core::ptr::null_mut();

// static DISPLAY: StaticCell<MyDisplayType<'static>> = StaticCell::new();

// 2 bytes per pixel
static BUF_LEN_BYTES: u32 = DISP_WIDTH * DISP_DRAW_BUFFER_HEIGHT * 2;
static BUF_LEN_ELEMENTS: u32 = DISP_WIDTH * DISP_DRAW_BUFFER_HEIGHT;
static mut BUF: [u8; BUF_LEN_BYTES as usize] = [0; BUF_LEN_BYTES as usize];

static SPI_BUS: StaticCell<
    Mutex<NoopRawMutex, RefCell<Spi<embassy_rp::peripherals::SPI1, Blocking>>>,
> = StaticCell::new();

//static mut LV_DISPLAY: MaybeUninit<*mut lvs::lv_display_t> = MaybeUninit::uninit();

// static mut DRAW_BUF: MaybeUninit<lvgl::sys::lv_disp_draw_buf_t> = MaybeUninit::uninit();
// static mut DISP_DRV: MaybeUninit<lvgl::sys::lv_disp_drv_t> = MaybeUninit::uninit();

// static mut INDEV_DRV: MaybeUninit<lvgl::sys::lv_indev_drv_t> = MaybeUninit::uninit();

// //static TITLE_STYLE: StaticCell<lv_style_t> = StaticCell::new();
// //static TITLE2_STYLE: StaticCell<lv_style_t> = StaticCell::new();

// struct UiItems {
//     coords_label: *mut lv_obj_t,
// }

// static mut UI_ITEMS: MaybeUninit<UiItems> = MaybeUninit::uninit();

// struct Buf<'a> {
//     buf: &'a mut [u8],
//     pos: usize,
// }

// impl<'a> core::fmt::Write for Buf<'a> {
//     fn write_str(&mut self, s: &str) -> core::fmt::Result {
//         let bytes = s.as_bytes();
//         let len = bytes.len();

//         if self.pos + len > self.buf.len() {
//             return Err(core::fmt::Error);
//         }

//         self.buf[self.pos..self.pos + len].copy_from_slice(bytes);
//         self.pos += len;
//         Ok(())
//     }
// }

// static COLUMN_DSC: [i16; 2] = [200, lvgl::sys::LV_GRID_TEMPLATE_LAST as i16];

// static ROW_DSC: [i16; 4] = [
//     LV_GRID_CONTENT as i16,
//     LV_GRID_CONTENT as i16,
//     LV_GRID_CONTENT as i16,
//     lvgl::sys::LV_GRID_TEMPLATE_LAST as i16,
// ];

#[derive(Copy, Clone)]
struct TouchState {
    x: i32,
    y: i32,
    pressed: bool,
}

static mut TOUCH_STATE: TouchState = TouchState {
    x: 0,
    y: 0,
    pressed: false,
};

// // One-time init guard
// //static mut STYLES_INITIALIZED: bool = false;

// // fn init_styles() {
// //     unsafe {
// //         let style = TITLE_STYLE.init(lv_style_t::default());
// //         lv_style_init(style);
// //         lv_style_set_text_font(style, &lv_font_montserrat_32 as *const lv_font_t);

// //         let style2 = TITLE2_STYLE.init(lv_style_t::default());
// //         lv_style_init(style2);
// //         lv_style_set_text_font(style2, &lv_font_montserrat_14 as *const _);
// //     }
// // }

extern "C" fn flush_cb(disp: *mut lvs::lv_display_t, area: *const lvs::lv_area_t, px_map: *mut u8) {
    //    info!("Flush callback start.");

    let area = unsafe { area.as_ref().unwrap() };
    let width = (area.x2 - area.x1 + 1) as usize;
    let height = (area.y2 - area.y1 + 1) as usize;

    let pixels = unsafe { core::slice::from_raw_parts(px_map as *const u16, width * height) };

    let rect = Rectangle::new(
        Point::new(area.x1.into(), area.y1.into()),
        Size::new(width as u32, height as u32),
    );

    let eg_pixels = pixels.iter().map(|c| Rgb565::from(RawU16::new(*c)));

    let display = unsafe { &mut *(DISPLAY as *mut MyDisplayType) };

    display.fill_contiguous(&rect, eg_pixels).unwrap();

    unsafe {
        lvs::lv_display_flush_ready(disp);
    }
}

// extern "C" fn flush_cb(
//     _disp_drv: *mut lvgl::sys::lv_disp_drv_t,
//     area: *const lvgl::sys::lv_area_t,
//     color_p: *mut lvgl::sys::lv_color_t,
// ) {
//     //  info!("Flush callback start.");
//     unsafe {
//         let disp_drv = &mut *_disp_drv;

//         let display = &mut *(disp_drv.user_data as *mut MyDisplayType);

//         let area = &*area;

//         let width = (area.x2 - area.x1 + 1) as usize;
//         let height = (area.y2 - area.y1 + 1) as usize;

//         let pixels = core::slice::from_raw_parts(color_p, width * height);

//         let rect = Rectangle::new(
//             Point::new(area.x1.into(), area.y1.into()),
//             Size::new(width as u32, height as u32),
//         );
//         let eg_pixels = pixels.iter().map(|c| Rgb565::from(RawU16::new(c.full)));

//         display.fill_contiguous(&rect, eg_pixels).unwrap();

//         lvgl::sys::lv_disp_flush_ready(_disp_drv);
//     }
// }

use core::ffi::{CStr, c_char};

unsafe extern "C" fn lvgl_log_cb(level: i8, msg: *const u8) {
    if msg.is_null() {
        return;
    }

    unsafe {
        let c_str = CStr::from_ptr(msg as *const u8);

        if let Ok(s) = c_str.to_str() {
            match level as u32 {
                lvs::LV_LOG_LEVEL_TRACE => defmt::trace!("LVGL: {}", s),
                //   lvs::LV_LOG_LEVEL_DEBUG => defmt::debug!("LVGL: {}", s),
                lvs::LV_LOG_LEVEL_INFO => defmt::info!("LVGL: {}", s),
                lvs::LV_LOG_LEVEL_WARN => defmt::warn!("LVGL: {}", s),
                lvs::LV_LOG_LEVEL_ERROR => defmt::error!("LVGL: {}", s),
                _ => defmt::info!("LVGL(?): {}", s),
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn touch_read_cb(
    _indev: *mut lvs::lv_indev_t,
    data: *mut lvs::lv_indev_data_t,
) {
    //    info!("Touch read callback start.");

    let d = unsafe { data.as_mut().unwrap() };

    unsafe {
      //  d.point.x = TOUCH_STATE.x;
      //  d.point.y = TOUCH_STATE.y;
      d.point.x = -10;
      d.point.y = 540;

        d.state = if TOUCH_STATE.pressed {
            lvs::lv_indev_state_t_LV_INDEV_STATE_PRESSED
        } else {
            lvs::lv_indev_state_t_LV_INDEV_STATE_RELEASED
        };
    }

    d.continue_reading = false;
    unsafe {
        if TOUCH_STATE.pressed {
            debug!(
                "touch_read cb pressed:{} at x:{}, y:{}",
                d.state, d.point.x, d.point.y
            );

            // debug!("rust size = {}", core::mem::size_of::<lv_indev_data_t>());
        }
    }
}

// extern "C" fn touch_read_cb(_drv: *mut lv_indev_drv_t, data: *mut lv_indev_data_t) {
//     unsafe {
//         let d = &mut *data;

//         d.point.x = TOUCH_STATE.x;
//         d.point.y = TOUCH_STATE.y;

//         d.state = if TOUCH_STATE.pressed {
//             lv_indev_state_t_LV_INDEV_STATE_PRESSED
//         } else {
//             lv_indev_state_t_LV_INDEV_STATE_RELEASED
//         };

//         d.continue_reading = false;

//         if TOUCH_STATE.pressed {
//             debug!(
//                 "touch_read cb pressed:{} at x:{}, y:{}",
//                 d.state, d.point.x, d.point.y
//             );

//             // debug!("rust size = {}", core::mem::size_of::<lv_indev_data_t>());
//         }
//     }
// }

// extern "C" fn btn_event_cb(_e: *mut lv_event_t) {
//     info!("BUTTON CLICKED");
// }

// fn draw_something_1() {
//     unsafe {
//         let disp = lvgl::sys::lv_disp_get_default();

//         lv_theme_default_init(
//             disp,
//             _LV_COLOR_MAKE(0, 0, 0),
//             _LV_COLOR_MAKE(40, 40, 40),
//             true, // dark mode
//             &lv_font_montserrat_14,
//         );

//         let screen = lvgl::sys::lv_disp_get_scr_act(disp);

//         // -------------------------------------------
//         let tv = lv_tabview_create(screen, LV_DIR_RIGHT as u8, 50);

//         /*Add 4 tabs (the tabs are page (lv_page) and can be scrolled*/
//         let tab1 = lv_tabview_add_tab(tv, b"Tab 1\0".as_ptr() as _);
//         let tab2 = lv_tabview_add_tab(tv, b"Tab 2\0".as_ptr() as _);
//         let tab3 = lv_tabview_add_tab(tv, b"Tab 3\0".as_ptr() as _);
//         let tab4 = lv_tabview_add_tab(tv, b"Tab 4\0".as_ptr() as _);

//         let tab_btns = lvgl::sys::lv_tabview_get_tab_btns(tv);

//         lvgl::sys::lv_obj_set_style_border_side(
//             tab_btns,
//             lvgl::sys::LV_BORDER_SIDE_LEFT as u8,
//             (lvgl::sys::LV_PART_ITEMS | lvgl::sys::LV_STATE_CHECKED) as u32,
//         );

//         // The first tab:

//         // create inner container
//         let grid = lv_obj_create(tab1);

//         // detach from page layout influence
//         lv_obj_clear_flag(grid, LV_OBJ_FLAG_SCROLLABLE as u32);

//         lv_obj_set_size(grid, 300, 200);

//         lv_obj_set_layout(grid, LV_LAYOUT_GRID as u32);

//         lv_obj_set_grid_dsc_array(grid, COLUMN_DSC.as_ptr(), ROW_DSC.as_ptr());

//         // Title
//         let title = lv_label_create(grid);
//         lv_label_set_text_static(title, b"Tab 1 Title\0".as_ptr() as _);
//         // Button
//         let btn1 = lv_btn_create(grid);
//         lv_obj_clear_flag(btn1, LV_OBJ_FLAG_PRESS_LOCK);
//         // Button label
//         let label = lv_label_create(btn1);
//         lv_label_set_text(label, b"Button 1\0".as_ptr() as _);
//         lv_obj_align(label, LV_ALIGN_CENTER as u8, 0, 0);
//         // Label 2
//         let label2 = lv_label_create(grid);
//         lv_label_set_text(label2, b"Hello\0".as_ptr() as _);

//         lv_obj_set_grid_cell(
//             title,
//             lv_grid_align_t_LV_GRID_ALIGN_CENTER,
//             0,
//             1,
//             lv_grid_align_t_LV_GRID_ALIGN_CENTER,
//             0,
//             1,
//         );
//         lv_obj_set_grid_cell(
//             btn1,
//             lv_grid_align_t_LV_GRID_ALIGN_CENTER,
//             0,
//             1,
//             lv_grid_align_t_LV_GRID_ALIGN_CENTER,
//             1,
//             1,
//         );
//         lv_obj_set_grid_cell(
//             label2,
//             lv_grid_align_t_LV_GRID_ALIGN_CENTER,
//             0,
//             1,
//             lv_grid_align_t_LV_GRID_ALIGN_CENTER,
//             2,
//             1,
//         );

//         /*Add content to the tabs*/
//         let label3 = lv_label_create(tab2);
//         lv_label_set_text(label3, b"Second Tab.\0".as_ptr() as _);

//         let label4 = lv_label_create(tab3);
//         lv_label_set_text(label4, b"Third Tab.\0".as_ptr() as _);

//         let label5 = lv_label_create(tab4);
//         lv_label_set_text(label5, b"Fourth Tab.\0".as_ptr() as _);

//         lv_obj_add_event_cb(
//             btn1,
//             Some(btn_event_cb),
//             lv_event_code_t_LV_EVENT_CLICKED,
//             core::ptr::null_mut(),
//         );
//     }
// }

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // get peripherals
    let p = embassy_rp::init(Default::default());
    info!("Hello World!");

    // unsafe {
    //     init_heap();
    // }

    unsafe {
        lvs::lv_init();
        lvs::lv_log_register_print_cb(Some(lvgl_log_cb));
    }
    info!("LightVGL initialized! Version: {}.{}.{}", lvs::LVGL_VERSION_MAJOR, lvs::LVGL_VERSION_MINOR, lvs::LVGL_VERSION_PATCH );

    // ------------------------------
    // Touch component:
    // Reset:
    let mut touch_res = Output::new(p.PIN_22, Level::Low);
    embassy_time::Timer::after(embassy_time::Duration::from_millis(50)).await;
    touch_res.set_high();
    embassy_time::Timer::after(embassy_time::Duration::from_millis(200)).await;

    // Start I2C and create a driver:
    let mut touch_config = i2c::Config::default();
    touch_config.frequency = TOUCH_FREQ;
    let i2c_bus = i2c::I2c::new_blocking(p.I2C1, p.PIN_27, p.PIN_26, touch_config);
    let mut touch = FT6336U::new(i2c_bus);

    // --------------------------------
    // Display component:
    // Create SPI
    let mut display_config = spi::Config::default();
    display_config.frequency = DISPLAY_FREQ;
    display_config.phase = spi::Phase::CaptureOnSecondTransition;
    display_config.polarity = spi::Polarity::IdleHigh;

    let spi: Spi<'_, _, Blocking> =
        Spi::new_blocking(p.SPI1, p.PIN_10, p.PIN_11, p.PIN_12, display_config.clone());
    let spi_bus = SPI_BUS.init(Mutex::new(RefCell::new(spi)));

    // Create a SPI device on a SPI bus:
    let display_spi =
        SpiDeviceWithConfig::new(spi_bus, Output::new(p.PIN_9, Level::High), display_config);

    let dcx = Output::new(p.PIN_8, Level::Low);
    let rst = Output::new(p.PIN_15, Level::Low);
    // dcx: 0 = command, 1 = data

    // display interface abstraction from SPI and DC
    let di = SPIInterface::new(display_spi, dcx);

    // Define the display from the display interface and initialize it
    let mut display: MyDisplayType = Builder::new(ST7796, di)
        .display_size(DISP_HEIGHT as u16, DISP_WIDTH as u16)
        .reset_pin(rst)
        .orientation(
            Orientation::new()
                .rotate(Rotation::Deg270)
                .flip_horizontal(),
        )
        .invert_colors(ColorInversion::Inverted)
        .color_order(ColorOrder::Bgr)
        .init(&mut Delay)
        .unwrap();
    display.clear(Rgb565::BLACK).unwrap();

    // --------------------------------
    // Draw a test string:
    let style = MonoTextStyle::new(&FONT_7X13, Rgb565::BLUE);
    Text::with_alignment(
        "Hello embedded_graphics + embassy + RP235x!",
        Point::new(10, 310),
        style,
        embedded_graphics::text::Alignment::Left,
    )
    .draw(&mut display)
    .unwrap();

    unsafe {
        DISPLAY = &display as *const _ as *mut ();
    }
    // --------------------------------
    // LightVGL:

    unsafe {
        // Create the display:
        let my_lv_display = lvs::lv_display_create(DISP_WIDTH as i32, DISP_HEIGHT as i32);

        // Set buffer:
        //#[allow(static_mut_refs)]
        lvs::lv_display_set_buffers(
            my_lv_display,
            //BUF.as_mut_ptr() as *mut core::ffi::c_void,
            &raw mut BUF as *mut core::ffi::c_void,
            core::ptr::null_mut(),
            BUF_LEN_BYTES,
            lvs::lv_display_render_mode_t_LV_DISPLAY_RENDER_MODE_PARTIAL,
        );

        // Set flush callback:
        lvs::lv_display_set_flush_cb(my_lv_display, Some(flush_cb));
    

    // // Step C: register display
    // unsafe {
    //     let draw_buf_ptr = ptr::addr_of_mut!(DRAW_BUF) as *mut lvgl::sys::lv_disp_draw_buf_t;
    //     let disp_drv_ptr = ptr::addr_of_mut!(DISP_DRV) as *mut lvgl::sys::lv_disp_drv_t;

    //     let buf_ptr = ptr::addr_of_mut!(BUF) as *mut c_void;
    //     let display_ref = DISPLAY.init(display);
    //     let disp_ptr = display_ref as *mut _ as *mut c_void;

    //     lvgl::sys::lv_disp_draw_buf_init(draw_buf_ptr, buf_ptr, core::ptr::null_mut(), BUF_LEN);

    //     lvgl::sys::lv_disp_drv_init(disp_drv_ptr);

    //     (*disp_drv_ptr).draw_buf = draw_buf_ptr;
    //     (*disp_drv_ptr).flush_cb = Some(flush_cb);

    //     (*disp_drv_ptr).hor_res = DISP_WIDTH as i16;
    //     (*disp_drv_ptr).ver_res = DISP_HEIGHT as i16;

    //     (*disp_drv_ptr).user_data = disp_ptr;

    //     let disp = lvgl::sys::lv_disp_drv_register(disp_drv_ptr);
    //     if disp.is_null() {
    //         crate::panic!("lv_disp_drv_register failed.");
    //     }
    //     lvgl::sys::lv_disp_set_default(disp);
    //     debug!("disp: {}", disp);
    // }

    // // Register touch input:
    
        let my_indev = lvs::lv_indev_create();
        lvs::lv_indev_set_type(my_indev, lv_indev_type_t_LV_INDEV_TYPE_POINTER);
        lvs::lv_indev_set_read_cb(my_indev, Some(touch_read_cb));

        // Set display for the indev:
        lvs::lv_indev_set_display(my_indev, my_lv_display);
        lvs::lv_indev_enable(my_indev, true);

        //     let indev_drv_ptr = ptr::addr_of_mut!(INDEV_DRV) as *mut lv_indev_drv_t;

        //     lv_indev_drv_init(indev_drv_ptr);

        //     (*indev_drv_ptr).type_ = lv_indev_type_t_LV_INDEV_TYPE_POINTER;
        //     (*indev_drv_ptr).read_cb = Some(touch_read_cb);

        //     let indev = lv_indev_drv_register(indev_drv_ptr);
        //     if indev.is_null() {
        //         crate::panic!("lv_indev_drv_register failed.");
        //     }

        //     debug!("disp from driver: {}", (*indev_drv_ptr).disp);
    }

    // // 4. Create something to draw
    // //draw_something_1();
    unsafe {
        //let disp = lvs::lv_display_get_default();

        let screen = lvs::lv_screen_active();

        //   lvgl::sys::lv_obj_add_flag(screen, lvgl::sys::LV_OBJ_FLAG_CLICKABLE);

        let btn = lvs::lv_button_create(screen);
        lvs::lv_obj_set_size(btn, 120, 60);
        //     lvgl::sys::lv_obj_add_flag(btn, lvgl::sys::LV_OBJ_FLAG_CLICKABLE);
        let label = lvs::lv_label_create(btn);
        lvs::lv_label_set_text(label, b"test\0".as_ptr() as _);
        lv_obj_align_to(label, btn, lvs::lv_align_t_LV_ALIGN_CENTER, 0, 0);
    }
    //     let label2 = lv_label_create(screen);
    //     lv_label_set_text(label2, b"Touch 1 Coords N/A\0".as_ptr() as _);
    //     lv_obj_align(label2, LV_ALIGN_BOTTOM_MID as u8, 0, 0);
    //     core::ptr::write(
    //         ptr::addr_of_mut!(UI_ITEMS) as *mut UiItems,
    //         UiItems {
    //             coords_label: label2,
    //         },
    //     );

    //     lv_obj_add_event_cb(
    //         btn,
    //         Some(btn_event_cb),
    //         lv_event_code_t_LV_EVENT_CLICKED,
    //         core::ptr::null_mut(),
    //     );
    // }

    _spawner.spawn(unwrap!(lvgl_task()));
    // _spawner.spawn(unwrap!(lvgl_tick_task()));
    // let style_small = MonoTextStyle::new(&FONT_7X13, Rgb565::CYAN);
    // let style_rect_blk = PrimitiveStyleBuilder::new()
    //     .stroke_color(Rgb565::BLACK)
    //     .fill_color(Rgb565::BLACK)
    //     .build();

    loop {
        // Input touch events:
        let touch_data = touch.scan().unwrap();

        // Rectangle::new(Point::new(280, 290), Size::new(200, 30))
        //     .into_styled(style_rect_blk)
        //     .draw(&mut display)
        //     .unwrap();

        unsafe {
            if touch_data.touch_count > 0 {
                //    info!("Touch x:{}, y:{}.",touch_data.points[0].x, touch_data.points[0].y);

                let t_x = touch_data.points[0].y as i32;
                let t_y = DISP_HEIGHT as i32 - touch_data.points[0].x as i32;
                TOUCH_STATE.x = t_x;
                TOUCH_STATE.y = t_y;
                TOUCH_STATE.pressed = true;

                // let s = str_format!(str64, "Coords x:{}, y:{}.", t_x, t_y);
                // Text::with_alignment(&s, Point::new(479, 310), style_small, Alignment::Right)
                //     .draw(&mut display)
                //     .unwrap();

                // // ==================================
                // let mut buffer = [0u8; 64];

                // let mut buf = Buf {
                //     buf: &mut buffer,
                //     pos: 0,
                // };

                // write!(buf, "Touch 1 Coords x:{}, y:{}", t_x, t_y).unwrap();

                // // null terminate (LVGL expects C string)
                // buffer[buf.pos] = 0;

                // let ui = &*ptr::addr_of!(UI_ITEMS).cast::<UiItems>();
                // lv_label_set_text(ui.coords_label, buffer.as_ptr() as _);

                // =====================
            } else {
                TOUCH_STATE.pressed = false;

                // Text::with_alignment(
                //     "*no touch*",
                //     Point::new(479, 310),
                //     style_small,
                //     Alignment::Right,
                // )
                // .draw(&mut display)
                // .unwrap();
            }
        }

        //    info!("Loop sleep");
        Timer::after(Duration::from_millis(10)).await;
        //    info!("Loop wake up");
    }
}
