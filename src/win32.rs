use std::ffi::c_void;
use std::time::{Duration,Instant};

pub const WIDTH: usize = 1056;
pub const HEIGHT: usize = 594;
const FRAME_INTERVAL:Duration=Duration::from_nanos(1_000_000_000/60);

pub struct FramePacer {
    deadline:Instant,
}

impl FramePacer {
    pub fn new()->Self { Self{deadline:Instant::now()+FRAME_INTERVAL} }

    pub fn wait(&mut self) {
        let now=Instant::now();
        if now<self.deadline {
            std::thread::sleep(self.deadline-now);
        }
        self.deadline=(self.deadline+FRAME_INTERVAL).max(now);
    }
}
type Handle = *mut c_void;
const NULL: Handle = std::ptr::null_mut();

#[repr(C)]
#[derive(Default)]
struct Point { x: i32, y: i32 }
#[repr(C)]
#[derive(Default)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)]
struct Message { window: Handle, id: u32, w: usize, l: isize, time: u32, point: Point, private: u32 }
#[repr(C)]
struct WindowClass {
    style: u32, callback: extern "system" fn(Handle,u32,usize,isize)->isize,
    extra_class: i32, extra_window: i32, instance: Handle, icon: Handle,
    cursor: Handle, background: Handle, menu: *const u8, class: *const u8,
}
#[repr(C)]
struct BitmapHeader {
    size: u32, width: i32, height: i32, planes: u16, depth: u16,
    compression: u32, bytes: u32, x_density: i32, y_density: i32, colors: u32, important: u32,
}

#[link(name="kernel32")]
extern "system" {
    fn GetModuleHandleA(name: Handle)->Handle;
    fn FreeConsole()->i32;
}

pub fn detach_console() { unsafe { FreeConsole(); } }
#[link(name="user32")]
extern "system" {
    fn RegisterClassA(class: *const WindowClass)->u16;
    fn CreateWindowExA(ex: u32,class: *const u8,title: *const u8,style: u32,x: i32,y: i32,w: i32,h: i32,parent: Handle,menu: Handle,instance: Handle,arg: Handle)->Handle;
    fn DefWindowProcA(window: Handle,message: u32,w: usize,l: isize)->isize;
    fn PostQuitMessage(code: i32);
    fn PeekMessageA(message: *mut Message,window: Handle,lo: u32,hi: u32,remove: u32)->i32;
    fn TranslateMessage(message: *const Message)->i32;
    fn DispatchMessageA(message: *const Message)->isize;
    fn DestroyWindow(window: Handle)->i32;
    fn GetForegroundWindow()->Handle;
    fn GetAsyncKeyState(key: i32)->i16;
    fn GetCursorPos(point: *mut Point)->i32;
    fn SetCursorPos(x: i32,y: i32)->i32;
    fn ScreenToClient(window: Handle,point: *mut Point)->i32;
    fn ClientToScreen(window: Handle,point: *mut Point)->i32;
    fn GetClientRect(window: Handle,rect: *mut Rect)->i32;
    fn GetDC(window: Handle)->Handle;
    fn ReleaseDC(window: Handle,dc: Handle)->i32;
    fn ShowCursor(show: i32)->i32;
    fn LoadIconA(instance: Handle,name: usize)->Handle;
    fn LoadCursorA(instance: Handle,name: usize)->Handle;
}
#[link(name="gdi32")]
extern "system" {
    fn StretchDIBits(dc: Handle,x: i32,y: i32,w: i32,h: i32,sx: i32,sy: i32,sw: i32,sh: i32,
                     pixels: *const u32,header: *const BitmapHeader,use_colors: u32,mode: u32)->i32;
}

extern "system" fn callback(window: Handle,id: u32,w: usize,l: isize)->isize {
    unsafe { match id {
        2 => { PostQuitMessage(0); 0 }
        20 => 1,
        _ => DefWindowProcA(window,id,w,l),
    } }
}

pub struct Window { handle: Handle, mouse_hidden: bool, input: [bool;256], previous: [bool;256], primary_click: Option<(i32,i32)>, wheel_delta:i32, wheel_steps:i32 }
impl Window {
    pub fn new()->Result<Self,String> {
        unsafe {
            let instance=GetModuleHandleA(NULL);
            let name=b"AardvarklandRust\0".as_ptr();
            let class=WindowClass {style:0,callback,extra_class:0,extra_window:0,instance,
                icon:LoadIconA(instance,101),cursor:LoadCursorA(NULL,32512),background:NULL,menu:std::ptr::null(),class:name};
            if RegisterClassA(&class)==0 { return Err(std::io::Error::last_os_error().to_string()); }
            let handle=CreateWindowExA(0,name,b"Aardvarkland\0".as_ptr(),
                0x10cf0000,i32::MIN,i32::MIN,1072,633,NULL,NULL,instance,NULL);
            if handle.is_null() { return Err(std::io::Error::last_os_error().to_string()); }
            Ok(Self{handle,mouse_hidden:false,input:[false;256],previous:[false;256],primary_click:None,wheel_delta:0,wheel_steps:0})
        }
    }

    pub fn poll(&mut self)->bool {
        if self.handle.is_null() { return false; }
        unsafe {
            let mut msg: Message=std::mem::zeroed();
            self.primary_click=None;
            while PeekMessageA(&mut msg,NULL,0,0,1)!=0 {
                if msg.id==0x12 { self.handle=NULL; return false; }
                if msg.window==self.handle && msg.id==0x0201 {
                    let x=msg.l as i16 as i32;
                    let y=(msg.l>>16) as i16 as i32;
                    self.primary_click=Some((x,y));
                }
                if msg.window==self.handle && msg.id==0x020a {
                    self.wheel_delta+=(msg.w>>16) as i16 as i32;
                }
                TranslateMessage(&msg);
                DispatchMessageA(&msg);
            }
            self.previous=self.input;
            let focus=GetForegroundWindow()==self.handle;
            if !focus { self.wheel_delta=0; }
            self.wheel_steps=self.wheel_delta/120;
            self.wheel_delta%=120;
            self.input=std::array::from_fn(|i| focus && GetAsyncKeyState(i as i32)<0);
            true
        }
    }
    pub fn wheel_steps(&self)->i32 { self.wheel_steps }
    pub fn focused(&self)->bool { unsafe { GetForegroundWindow()==self.handle } }
    pub fn held(&self,key: usize)->bool { self.input[key] }
    pub fn pressed(&self,key: usize)->bool { self.input[key] && !self.previous[key] }
    fn frame_point(&self,(x,y):(i32,i32))->Option<(i32,i32)> {
        let mut rect=Rect::default();
        unsafe { GetClientRect(self.handle,&mut rect); }
        if !(0..rect.right).contains(&x) || !(0..rect.bottom).contains(&y) { return None; }
        Some(((i64::from(x)*WIDTH as i64/i64::from(rect.right)) as i32,
            (i64::from(y)*HEIGHT as i64/i64::from(rect.bottom)) as i32))
    }
    pub fn cursor_in_frame(&self)->Option<(i32,i32)> {
        let mut cursor=Point::default();
        if !self.focused() || unsafe {
            GetCursorPos(&mut cursor)==0 || ScreenToClient(self.handle,&mut cursor)==0
        } { return None; }
        self.frame_point((cursor.x,cursor.y))
    }
    pub fn primary_click_in_frame(&self)->Option<(i32,i32)> {
        if !self.focused() { return None; }
        self.frame_point(self.primary_click?)
    }
    pub fn aim(&mut self,capture: bool)->i32 {
        unsafe {
            let mut rect=Rect::default();
            GetClientRect(self.handle,&mut rect);
            let active=capture && GetForegroundWindow()==self.handle && rect.right>0 && rect.bottom>0;
            let changed=active!=self.mouse_hidden;
            if changed { ShowCursor(i32::from(!active)); self.mouse_hidden=active; }
            if !active { return 0; }
            let mut center=Point{x:rect.right/2,y:rect.bottom/2};
            let mut cursor=Point::default();
            if ClientToScreen(self.handle,&mut center)==0 || GetCursorPos(&mut cursor)==0 { return 0; }
            SetCursorPos(center.x,center.y);
            if changed { 0 } else { cursor.x-center.x }
        }
    }
    pub fn present(&self,pixels: &[u32],width:usize,height:usize) {
        unsafe {
            let mut rect=Rect::default();
            GetClientRect(self.handle,&mut rect);
            if rect.right<=0 || rect.bottom<=0 { return; }
            let dc=GetDC(self.handle);
            if dc.is_null() { return; }
            let header=BitmapHeader{size:40,width:width as i32,height:-(height as i32),
                planes:1,depth:32,compression:0,bytes:0,x_density:0,y_density:0,colors:0,important:0};
            StretchDIBits(dc,0,0,rect.right,rect.bottom,0,0,width as i32,height as i32,
                pixels.as_ptr(),&header,0,0xcc0020);
            ReleaseDC(self.handle,dc);
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if self.mouse_hidden { ShowCursor(1); }
            if !self.handle.is_null() { DestroyWindow(self.handle); }
        }
    }
}
