//! Optional Windows edge docking. It never launches, stops, updates, or writes port files.
//! Window movement stays on the UI thread; the native pointer probe wakes that thread only
//! when its hit-test changes. No global hook, no injected DLL, no AppBar/work-area reservation.
use serde::{Deserialize, Serialize};
use eframe::egui;
#[cfg(any(target_os="windows", test))]
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub(super) enum Edge { Left, #[default] Right }
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub enabled: bool,
    pub edge: Edge,
    pub monitor: Option<String>,
    pub activation_px: u16,
    pub open_ms: u16,
    pub hide_ms: u16,
    pub enter_ms: u16,
    pub exit_ms: u16,
    pub indicator: bool,
    pub block_fullscreen: bool,
}
impl Default for Settings {
    fn default() -> Self { Self { enabled: false, edge: Edge::Right, monitor: None, activation_px: 2,
        open_ms: 0, hide_ms: 150, enter_ms: 80, exit_ms: 80, indicator: true, block_fullscreen: false } }
}
impl Settings {
    pub fn normalize(&mut self) {
        self.activation_px = self.activation_px.clamp(1, 24);
        self.open_ms = self.open_ms.min(2000);
        self.hide_ms = self.hide_ms.min(5000);
        self.enter_ms = self.enter_ms.clamp(40, 1000);
        self.exit_ms = self.exit_ms.clamp(40, 1000);
    }
}
#[cfg_attr(not(target_os="windows"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Phase { #[default] Disabled, Hidden, Revealing, Visible, Hiding, Pinned }
#[cfg_attr(not(target_os="windows"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Issue { #[cfg(not(windows))] Unavailable, UnsafeEdge, MissingMonitor, WindowTooLarge, NativeFailure, WindowState }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[cfg(any(target_os="windows", test))]
impl Rect {
    fn width(self) -> i32 { self.right - self.left }
    fn height(self) -> i32 { self.bottom - self.top }
    fn moved(self, x: i32, y: i32) -> Self { Self { left: x, top: y, right: x + self.width(), bottom: y + self.height() } }
    fn overlaps(self, b: Self) -> bool { self.left < b.right && self.right > b.left && self.top < b.bottom && self.bottom > b.top }
    fn contains(self, x: i32, y: i32) -> bool { x >= self.left && x < self.right && y >= self.top && y < self.bottom }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Monitor { pub id: String, pub label: String, rect: Rect, work: Rect, handle: usize }
#[cfg(any(target_os="windows", test))]
#[derive(Debug, Clone, Copy)]
struct Geometry { visible: Rect, hidden: Rect, edge_rect: Rect, edge: Edge, sensitivity: i32 }
#[cfg(any(target_os="windows", test))]
impl Geometry {
    fn new(window: Rect, monitor: &Monitor, monitors: &[Monitor], settings: &Settings, dpi: u32) -> Result<Self, Issue> {
        let w = window.width(); let h = window.height();
        if w <= 0 || h <= 0 || w > monitor.work.width() || h > monitor.work.height() { return Err(Issue::WindowTooLarge); }
        let y = window.top.clamp(monitor.work.top, monitor.work.bottom - h);
        let x = match settings.edge { Edge::Right => monitor.work.right - w, Edge::Left => monitor.work.left };
        let hx = match settings.edge { Edge::Right => monitor.rect.right, Edge::Left => monitor.rect.left - w };
        let hidden = window.moved(hx, y);
        // Do not place the window across another display or activate at a shared internal edge.
        // The full sweep is checked, not only the final rectangle.
        let sweep = Rect { left: x.min(hx), right: (x+w).max(hx+w), top: y, bottom: y+h };
        let sensitivity = ((settings.activation_px as i32 * dpi.clamp(96, 768) as i32 + 95)/96).max(1);
        let edge_rect = match settings.edge {
            Edge::Right => Rect { left: monitor.rect.right-sensitivity, right: monitor.rect.right, top: monitor.rect.top, bottom: monitor.rect.bottom },
            Edge::Left => Rect { left: monitor.rect.left, right: monitor.rect.left+sensitivity, top: monitor.rect.top, bottom: monitor.rect.bottom },
        };
        let adjacent = match settings.edge {
            Edge::Right => Rect { left: monitor.rect.right, right: monitor.rect.right+1, top: monitor.rect.top, bottom: monitor.rect.bottom },
            Edge::Left => Rect { left: monitor.rect.left-1, right: monitor.rect.left, top: monitor.rect.top, bottom: monitor.rect.bottom },
        };
        if monitors.iter().any(|m| m.id != monitor.id && (m.rect.overlaps(sweep) || m.rect.overlaps(adjacent))) { return Err(Issue::UnsafeEdge); }
        Ok(Self { visible: window.moved(x,y), hidden, edge_rect, edge: settings.edge, sensitivity })
    }
}
#[cfg(any(target_os="windows", test))]
#[derive(Clone, Copy)]
struct Motion { start: i32, end: i32, at: Instant, duration: Duration }
#[cfg(any(target_os="windows", test))]
impl Motion {
    fn sample(self, now: Instant) -> (i32, bool) {
        let t = if self.duration.is_zero() { 1.0 } else { (now.saturating_duration_since(self.at).as_secs_f64()/self.duration.as_secs_f64()).clamp(0.0,1.0) };
        let smooth = t*t*(3.0-2.0*t);
        ((self.start as f64 + (self.end-self.start) as f64*smooth).round() as i32, t>=1.0)
    }
}

#[cfg(target_os="windows")]
mod native {
    use super::*;
    use std::{ffi::c_void, ptr::{null, null_mut}, sync::{Arc, Mutex, mpsc}, thread};
    type Handle = *mut c_void;
    #[repr(C)] #[derive(Default)] struct Point { x: i32, y: i32 }
    #[repr(C)] struct Info { size: u32, monitor: Rect, work: Rect, flags: u32, device: [u16;32] }
    #[repr(C)] struct WindowClass { style: u32, procedure: Option<unsafe extern "system" fn(Handle,u32,usize,isize)->isize>, cls_extra:i32, wnd_extra:i32, instance:Handle, icon:Handle, cursor:Handle, brush:Handle, menu:*const u16, name:*const u16 }
    #[link(name="user32")] extern "system" {
        fn FindWindowW(class:*const u16,title:*const u16)->Handle;
        fn GetWindowThreadProcessId(hwnd:Handle,pid:*mut u32)->u32;
        fn GetWindowRect(hwnd:Handle,rect:*mut Rect)->i32;
        fn GetCursorPos(point:*mut Point)->i32;
        fn WindowFromPoint(point:Point)->Handle;
        fn GetAncestor(hwnd:Handle,flags:u32)->Handle;
        fn GetWindowRgn(hwnd:Handle,region:Handle)->i32;
        fn SetWindowRgn(hwnd:Handle,region:Handle,redraw:i32)->i32;
        fn GetForegroundWindow()->Handle;
        fn GetWindow(hwnd:Handle,cmd:u32)->Handle;
        fn IsIconic(hwnd:Handle)->i32;
        fn IsZoomed(hwnd:Handle)->i32;
        fn IsWindowVisible(hwnd:Handle)->i32;
        fn GetAsyncKeyState(key:i32)->i16;
        fn MonitorFromWindow(hwnd:Handle,flags:u32)->Handle;
        fn GetMonitorInfoW(monitor:Handle,info:*mut Info)->i32;
        fn EnumDisplayMonitors(dc:Handle,clip:*const Rect,callback:Option<unsafe extern "system" fn(Handle,Handle,*mut Rect,isize)->i32>,data:isize)->i32;
        fn SetWindowPos(hwnd:Handle,after:Handle,x:i32,y:i32,cx:i32,cy:i32,flags:u32)->i32;
        fn GetDpiForWindow(hwnd:Handle)->u32;
        fn RegisterClassW(class:*const WindowClass)->u16;
        fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:Handle,menu:Handle,instance:Handle,param:Handle)->Handle;
        fn DestroyWindow(hwnd:Handle)->i32;
        fn SetLayeredWindowAttributes(hwnd:Handle,key:u32,alpha:u8,flags:u32)->i32;
        fn DefWindowProcW(hwnd:Handle,msg:u32,w:usize,l:isize)->isize;
    }
    #[link(name="kernel32")] extern "system" { fn GetModuleHandleW(name:*const u16)->Handle; }
    #[link(name="gdi32")] extern "system" { fn CreateSolidBrush(color:u32)->Handle; fn CreateRectRgn(left:i32,top:i32,right:i32,bottom:i32)->Handle; fn DeleteObject(object:Handle)->i32; }
    fn wide(text:&str)->Vec<u16> { text.encode_utf16().chain(Some(0)).collect() }
    pub fn hwnd()->usize { unsafe {
        let h=FindWindowW(null(),wide("RunnerAuto").as_ptr()); let mut pid=0;
        if h.is_null() || GetWindowThreadProcessId(h,&mut pid)==0 || pid!=std::process::id() { 0 } else { h as usize }
    } }
    pub fn rect(h:usize)->Option<Rect> { let mut r=Rect::default(); (h!=0 && unsafe{GetWindowRect(h as Handle,&mut r)}!=0).then_some(r) }
    pub fn cursor()->Option<(i32,i32)> { let mut p=Point::default(); (unsafe{GetCursorPos(&mut p)}!=0).then_some((p.x,p.y)) }
    pub fn foreground()->usize { unsafe{GetForegroundWindow() as usize} }
    pub fn dpi(h:usize)->u32 { unsafe{GetDpiForWindow(h as Handle)}.max(96) }
    pub fn unavailable_window(h:usize)->bool { h==0 || unsafe{IsIconic(h as Handle)!=0 || IsWindowVisible(h as Handle)==0} }
    pub fn minimized(h:usize)->Option<bool> { if h==0 { None } else { Some(unsafe { IsIconic(h as Handle)!=0 }) } }
    pub fn maximized(h:usize)->bool { h!=0 && unsafe{IsZoomed(h as Handle)!=0} }
    pub fn over_window(h:usize,x:i32,y:i32)->bool { unsafe {
        let hit=WindowFromPoint(Point{x,y}); !hit.is_null() && (hit as usize==h || GetAncestor(hit,2) as usize==h)
    } }
    // An empty native window region hides a maximized/snapped window without restoring,
    // moving, resizing, minimizing or reserving desktop space. Never overwrite a custom region.
    fn region_kind(h:usize)->i32 { unsafe {
        let r=CreateRectRgn(0,0,0,0); if r.is_null(){return -1;}
        let kind=GetWindowRgn(h as Handle,r); DeleteObject(r); kind
    } }
    pub fn clipped(h:usize)->bool {h!=0 && region_kind(h)==1}
    pub fn clear_clip(h:usize)->bool {
        if h==0{return false;}
        match region_kind(h){1=>unsafe{SetWindowRgn(h as Handle,null_mut(),1)!=0},0|2|3=>true,_=>false}
    }
    pub fn raise_without_activation(h:usize) {
        if h!=0 && h==hwnd(){unsafe{SetWindowPos(h as Handle,null_mut(),0,0,0,0,0x0010|0x0001|0x0002);}}
    }
    pub fn set_clipped(h:usize)->bool { unsafe {
        if h==0 || h!=hwnd(){return false;}
        match region_kind(h){1=>return true,0=>{},_=>return false}
        let r=CreateRectRgn(0,0,0,0); if r.is_null(){return false;}
        // On success the system owns the region; on failure the caller must free it.
        if SetWindowRgn(h as Handle,r,1)==0{DeleteObject(r);return false;}
        true
    } }
    pub fn interacting(h:usize)->bool { unsafe {
        let fg=GetForegroundWindow();
        let mut owner=fg;
        // Native file pickers and owned dialogs must never be hidden behind the dock.
        for _ in 0..16 { if owner.is_null(){break;} if owner as usize==h && fg as usize!=h {return true;} owner=GetWindow(owner,4); }
        [1,2,4].into_iter().any(|key| GetAsyncKeyState(key)<0)
    } }
    pub fn move_to(h:usize,r:Rect,raise:bool,resize:bool)->bool {
        if h==0 || h!=hwnd(){return false;}
        let flags=0x0010 | (if raise {0} else {0x0004}) | (if resize {0} else {0x0001});
        unsafe{SetWindowPos(h as Handle,null_mut(),r.left,r.top,r.width(),r.height(),flags)!=0}
    }
    pub fn current_monitor(h:usize)->usize { unsafe{MonitorFromWindow(h as Handle,2) as usize} }
    unsafe extern "system" fn collect(h:Handle,_dc:Handle,_rect:*mut Rect,data:isize)->i32 {
        let mut i=Info{size:std::mem::size_of::<Info>() as u32,monitor:Rect::default(),work:Rect::default(),flags:0,device:[0;32]};
        if GetMonitorInfoW(h,&mut i)!=0 {
            let len=i.device.iter().position(|v|*v==0).unwrap_or(i.device.len());
            let id=String::from_utf16_lossy(&i.device[..len]);
            let label=format!("{} · {} × {}",id.trim_start_matches("\\\\.\\"),i.monitor.width(),i.monitor.height());
            (*(data as *mut Vec<Monitor>)).push(Monitor{id,label,rect:i.monitor,work:i.work,handle:h as usize});
        }
        1
    }
    pub fn monitors()->Vec<Monitor> { let mut list=Vec::<Monitor>::new(); unsafe{EnumDisplayMonitors(null_mut(),null(),Some(collect),&mut list as *mut _ as isize);} list.sort_by(|a,b|a.id.cmp(&b.id)); list }
    pub fn fullscreen(h:usize,monitors:&[Monitor])->bool {
        let f=foreground(); if f==0 || f==h{return false;}
        let Some(r)=rect(f) else{return false;};
        monitors.iter().any(|m| r.left<=m.rect.left+1 && r.top<=m.rect.top+1 && r.right>=m.rect.right-1 && r.bottom>=m.rect.bottom-1)
    }
    // A native non-activating, hit-test-transparent accent strip. It does not reserve desktop space.
    unsafe extern "system" fn indicator_proc(h:Handle,msg:u32,w:usize,l:isize)->isize {
        if msg==0x0084 { -1 } else { DefWindowProcW(h,msg,w,l) }
    }
    pub fn indicator(g:Geometry)->usize { unsafe {
        use std::sync::OnceLock;
        static REGISTERED:OnceLock<bool>=OnceLock::new();
        let class=wide("RunnerAutoEdgeIndicator"); let instance=GetModuleHandleW(null());
        if !*REGISTERED.get_or_init(||{
            let brush=CreateSolidBrush(0x00C0F913); if brush.is_null(){return false;}
            let cls=WindowClass{style:0,procedure:Some(indicator_proc),cls_extra:0,wnd_extra:0,instance,icon:null_mut(),cursor:null_mut(),brush,menu:null(),name:class.as_ptr()};
            if RegisterClassW(&cls)==0 {DeleteObject(brush);false}else{true}
        }) {return 0;}
        let w=g.sensitivity.min(4); let h=72.min(g.edge_rect.height());
        let x=if g.edge==Edge::Right{g.edge_rect.right-w}else{g.edge_rect.left};
        let y=g.edge_rect.top+(g.edge_rect.height()-h)/2;
        let window=CreateWindowExW(0x08000000|0x00000080|0x00000020|0x00080000,class.as_ptr(),wide("").as_ptr(),0x80000000,x,y,w,h,null_mut(),null_mut(),instance,null_mut());
        if window.is_null(){return 0;}
        if SetLayeredWindowAttributes(window,0,255,2)==0 || SetWindowPos(window,(-1isize) as Handle,x,y,w,h,0x0010|0x0040)==0 {DestroyWindow(window);return 0;}
        window as usize
    } }
    pub fn destroy_indicator(h:usize){if h!=0{unsafe{DestroyWindow(h as Handle);}}}
    // Used exclusively by explicit restore from the tray or a second RunnerAuto invocation.
    pub fn recover_offscreen(hwnd:usize) {
        let _=clear_clip(hwnd);
        let Some(r)=rect(hwnd) else{return;};let displays=monitors();
        if displays.iter().any(|m|m.rect.overlaps(r)){return;}
        if let Some(m)=displays.iter().find(|m|m.handle==current_monitor(hwnd)).or_else(||displays.first()) {
            unsafe{SetWindowPos(hwnd as Handle,null_mut(),m.work.left,m.work.top,0,0,0x4000|0x0010|0x0004|0x0001);}
        }
    }

    #[derive(Clone,Copy)] pub struct Target { pub hwnd:usize, pub edge:Rect, pub visible:Rect, pub hidden:bool, pub clip_mode:bool, pub tick:Instant }
    pub struct Probe { target:Arc<Mutex<Option<Target>>>, stop:mpsc::Sender<()>, thread:Option<thread::JoinHandle<()>> }
    impl Probe {
        pub fn new(ctx:egui::Context)->Self {
            let target=Arc::new(Mutex::new(None::<Target>)); let read=target.clone(); let (stop,rx)=mpsc::channel();
            let thread=thread::spawn(move||{
                let mut previous=None; let mut last_wake=Instant::now(); let mut last_rescue=Instant::now();
                loop {
                    match rx.recv_timeout(Duration::from_millis(80)){Ok(())|Err(mpsc::RecvTimeoutError::Disconnected)=>break,Err(mpsc::RecvTimeoutError::Timeout)=>{}}
                    let target=read.lock().ok().and_then(|v|*v);
                    let Some(t)=target else {previous=None;continue;};
                    // A hidden dock only needs the edge hit and explicit focus restoration.
                    // Mouse clicks/hover in other applications must not wake the renderer.
                    let hit=cursor().map(|(x,y)| {
                        if t.hidden {
                            (false,t.edge.contains(x,y),(foreground()==t.hwnd) as usize,false)
                        } else {
                            (over_window(t.hwnd,x,y),t.edge.contains(x,y),foreground(),interacting(t.hwnd))
                        }
                    });
                    if hit!=previous || last_wake.elapsed()>=Duration::from_secs(1){ctx.request_repaint();last_wake=Instant::now();}
                    previous=hit;
                    // If the graphics backend stops delivering repaints to an off-screen window,
                    // fail open instead of leaving the launcher unreachable. Queue the move to its
                    // owning thread, without activating it or waiting for a window message.
                    if t.hidden && t.tick.elapsed()>=Duration::from_secs(4) && last_rescue.elapsed()>=Duration::from_secs(2) && t.hwnd==hwnd() && !unavailable_window(t.hwnd) {
                        // Avoid using a stale target after suspension or a new UI tick.
                        if !read.lock().ok().and_then(|v|*v).is_some_and(|latest|latest.tick==t.tick && latest.hwnd==t.hwnd){continue;}
                        let displays=monitors();
                        if t.clip_mode && clipped(t.hwnd) {
                            // Fail open if the hidden viewport stops processing repaint events.
                            let _=clear_clip(t.hwnd);last_rescue=Instant::now();ctx.request_repaint();
                        } else if !t.clip_mode && rect(t.hwnd).is_some_and(|r| !displays.iter().any(|m|m.rect.overlaps(r))) {
                            let mut safe=t.visible;
                            if !displays.iter().any(|m|m.work.overlaps(safe)) {if let Some(m)=displays.first(){safe=safe.moved(m.work.left,m.work.top);}}
                            unsafe{SetWindowPos(t.hwnd as Handle,null_mut(),safe.left,safe.top,0,0,0x4000|0x0010|0x0004|0x0001);}
                            last_rescue=Instant::now();ctx.request_repaint();
                        }
                    }
                }
            });
            Self{target,stop,thread:Some(thread)}
        }
        pub fn set(&self,value:Option<Target>){if let Ok(mut slot)=self.target.lock(){*slot=value;}}
    }
    impl Drop for Probe {
        fn drop(&mut self){
            self.set(None);let _=self.stop.send(());
            // A Win32 recovery call can wait for the owning UI thread. Joining here
            // could deadlock that thread. The stop channel ends the probe promptly.
            drop(self.thread.take());
        }
    }
}

#[cfg(target_os="windows")]
struct Session { hwnd:usize, original:Rect, geometry:Geometry, last:Rect, foreground:usize, clip_mode:bool, maximized:bool }

#[derive(Default)]
pub(super) struct Controller {
    pub phase:Phase,
    pub pinned:bool,
    pub issue:Option<Issue>,
    #[cfg(target_os="windows")] session:Option<Session>,
    #[cfg(target_os="windows")] retry_at:Option<Instant>,
    #[cfg(target_os="windows")] settings:Option<Settings>,
    #[cfg(target_os="windows")] motion:Option<Motion>,
    #[cfg(target_os="windows")] deadline:Option<Instant>,
    #[cfg(target_os="windows")] probe:Option<native::Probe>,
    #[cfg(target_os="windows")] indicator:usize,
    #[cfg(target_os="windows")] displays:Vec<Monitor>,
    #[cfg(target_os="windows")] display_at:Option<Instant>,
}
impl Controller {
    pub fn supported()->bool { cfg!(target_os="windows") }
    pub fn hidden(&self)->bool { self.phase==Phase::Hidden }
    pub fn monitors(&self)->&[Monitor] {
        #[cfg(target_os="windows")] { &self.displays }
        #[cfg(not(target_os="windows"))] { &[] }
    }
    pub fn suspend(&mut self) {
        #[cfg(target_os="windows")] {
            self.probe=None;
            self.clear_indicator();
            if let Some(session)=self.session.take() {
                if session.clip_mode { let _=native::clear_clip(session.hwnd); }
                // Don't undo a user's manual maximize, resize or Snap operation.
                let displays=native::monitors();
                let unreachable=native::rect(session.hwnd).is_some_and(|r| !displays.iter().any(|m|m.rect.overlaps(r)));
                if !session.clip_mode && !native::maximized(session.hwnd) && (native::rect(session.hwnd)==Some(session.last) || unreachable) && !native::unavailable_window(session.hwnd) {
                    let mut r=session.original;
                    if !displays.iter().any(|m| m.work.overlaps(r)) {
                        if let Some(m)=displays.first() { r=r.moved(m.work.left,m.work.top); }
                    }
                    let _=native::move_to(session.hwnd,r,false,true);
                }
            }
            self.motion=None;self.deadline=None;self.settings=None;self.probe=None;self.display_at=None;
        }
        self.phase=Phase::Disabled; self.issue=None;
    }
    #[cfg(target_os="windows")]
    fn clear_indicator(&mut self){native::destroy_indicator(std::mem::take(&mut self.indicator));}
    #[cfg(target_os="windows")]
    fn transition(&mut self, reveal:bool, settings:&Settings, reduced:bool, now:Instant){
        let Some(s)=self.session.as_ref() else{return;};
        if s.clip_mode {
            let hwnd=s.hwnd;
            let ok=if reveal{native::clear_clip(hwnd)}else{native::set_clipped(hwnd)};
            self.deadline=None;self.motion=None;self.clear_indicator();
            if ok {
                if reveal {native::raise_without_activation(hwnd);}
                self.phase=if reveal{if self.pinned{Phase::Pinned}else{Phase::Visible}}else{Phase::Hidden};
            }
            else {self.suspend();self.issue=Some(Issue::NativeFailure);self.retry_at=Some(now+Duration::from_secs(2));}
            return;
        }
        let current=native::rect(s.hwnd).unwrap_or(s.last);
        self.motion=Some(Motion{start:current.left,end:if reveal{s.geometry.visible.left}else{s.geometry.hidden.left},at:now,duration:Duration::from_millis(if reduced{0}else if reveal{settings.enter_ms as u64}else{settings.exit_ms as u64})});
        self.deadline=None;self.phase=if reveal{Phase::Revealing}else{Phase::Hiding};self.clear_indicator();
    }
    pub fn tick(&mut self, settings:&Settings,ctx:&egui::Context,suspended:bool,block_hide:bool,game:bool,reduced:bool)->bool {
        #[cfg(not(target_os="windows"))] {let _=(ctx,suspended,block_hide,game,reduced);self.phase=Phase::Disabled;self.issue=settings.enabled.then_some(Issue::Unavailable);false}
        #[cfg(target_os="windows")] {self.tick_windows(settings,ctx,suspended,block_hide,game,reduced)}
    }
    #[cfg(target_os="windows")]
    fn tick_windows(&mut self,settings:&Settings,ctx:&egui::Context,suspended:bool,block_hide:bool,game:bool,reduced:bool)->bool {
        if !settings.enabled || suspended {if self.phase!=Phase::Disabled || self.probe.is_some(){self.suspend();}if !settings.enabled{self.pinned=false;self.retry_at=None;self.issue=None;}return false;}
        let mut settings=settings.clone();settings.normalize();
        let changed_geometry=self.settings.as_ref().is_some_and(|old|old.edge!=settings.edge||old.monitor!=settings.monitor||old.activation_px!=settings.activation_px);
        if changed_geometry {self.suspend();self.retry_at=None;}
        self.settings=Some(settings.clone());
        let now=Instant::now();
        if let Some(until)=self.retry_at {
            if now<until {ctx.request_repaint_after(until.saturating_duration_since(now));return false;}
            self.retry_at=None;
        }
        let hwnd=native::hwnd();
        if native::unavailable_window(hwnd){self.suspend();self.issue=Some(Issue::WindowState);ctx.request_repaint_after(Duration::from_millis(250));return false;}
        if self.display_at.is_none_or(|t|now.saturating_duration_since(t)>=Duration::from_secs(1)) {
            let displays=native::monitors();
            if displays!=self.displays && self.session.is_some(){self.suspend();self.settings=Some(settings.clone());}
            self.displays=displays;self.display_at=Some(now);
        }
        if self.session.is_none(){
            let Some(window)=native::rect(hwnd)else{self.issue=Some(Issue::NativeFailure);ctx.request_repaint_after(Duration::from_secs(1));return false;};
            let selected=if let Some(id)=settings.monitor.as_ref(){self.displays.iter().find(|m|&m.id==id)}else{self.displays.iter().find(|m|m.handle==native::current_monitor(hwnd))};
            let Some(monitor)=selected.cloned()else{self.issue=Some(Issue::MissingMonitor);ctx.request_repaint_after(Duration::from_secs(1));return false;};
            // Wait until the user's drag/resize ends before taking ownership of geometry.
            if native::interacting(hwnd) {ctx.request_repaint_after(Duration::from_millis(100));return false;}
            let w=monitor.work; let near=|a:i32,b:i32|(a-b).abs()<=16;
            let zoomed=native::maximized(hwnd);
            let snapped=(near(window.width(),w.width()/2)||near(window.width(),w.width())) && (near(window.height(),w.height())||near(window.height(),w.height()/2)) && (near(window.left,w.left)||near(window.right,w.right)) && (near(window.top,w.top)||near(window.bottom,w.bottom));
            let clip_mode=zoomed||snapped;
            // Keep maximized/Snap layouts on their actual display; switching to a different
            // display while maximized requires restoring the window first.
            if clip_mode && monitor.handle!=native::current_monitor(hwnd) {self.issue=Some(Issue::WindowState);ctx.request_repaint_after(Duration::from_millis(500));return false;}
            let bounds=if clip_mode{monitor.work}else{window};
            let mut geometry=match Geometry::new(bounds,&monitor,&self.displays,&settings,native::dpi(hwnd)){Ok(v)=>v,Err(e)=>{self.issue=Some(e);ctx.request_repaint_after(Duration::from_secs(1));return false;}};
            let last=if clip_mode {geometry.visible=window;window} else {
                if !native::move_to(hwnd,geometry.visible,false,false){self.issue=Some(Issue::NativeFailure);ctx.request_repaint_after(Duration::from_secs(1));return false;}
                let last=native::rect(hwnd).unwrap_or(geometry.visible);
                geometry=match Geometry::new(last,&monitor,&self.displays,&settings,native::dpi(hwnd)) {
                    Ok(g)=>g, Err(e)=>{let _=native::move_to(hwnd,window,false,true);self.issue=Some(e);ctx.request_repaint_after(Duration::from_secs(1));return false;}
                };last
            };
            self.session=Some(Session{hwnd,original:window,geometry,last,foreground:native::foreground(),clip_mode,maximized:zoomed});
            self.issue=None;self.phase=Phase::Visible;self.deadline=None;
            self.probe=Some(native::Probe::new(ctx.clone()));
            if let Some(p)=&self.probe{p.set(Some(native::Target{hwnd,edge:geometry.edge_rect,visible:geometry.visible,hidden:false,clip_mode,tick:now}));}
        }
        let (g,last,previous_foreground,clip_mode,zoomed)= {let s=self.session.as_ref().unwrap();(s.geometry,s.last,s.foreground,s.clip_mode,s.maximized)};
        let Some(current)=native::rect(hwnd)else{self.suspend();self.issue=Some(Issue::NativeFailure);return false;};
        if clip_mode && self.hidden() && !native::clipped(hwnd) {
            // Explicit taskbar/tray restoration or fail-open recovery must not set the pin.
            self.phase=Phase::Visible;self.deadline=None;self.clear_indicator();
        }
        let resized=current.width()!=last.width()||current.height()!=last.height();
        if (current!=last && self.motion.is_none()) || resized || zoomed!=native::maximized(hwnd) {
            // Manual geometry changes are transient. Recalculate after a short settling period,
            // preserving the new user-selected bounds and never mutating the manual pin.
            let was_hidden=matches!(self.phase,Phase::Hidden|Phase::Hiding);
            if !was_hidden || resized || zoomed!=native::maximized(hwnd) {
                if clip_mode {let _=native::clear_clip(hwnd);}
                self.session=None;
            }
            self.suspend();self.settings=Some(settings.clone());self.retry_at=Some(now+Duration::from_millis(250));
            ctx.request_repaint_after(Duration::from_millis(250));return false;
        }
        let fg=native::foreground();if let Some(s)=self.session.as_mut(){s.foreground=fg;}
        let full=settings.block_fullscreen && (game || native::fullscreen(hwnd,&self.displays));
        let inside=native::cursor().is_some_and(|(x,y)|native::over_window(hwnd,x,y));
        let edge=native::cursor().is_some_and(|(x,y)|g.edge_rect.contains(x,y));
        let focus_restore=fg==hwnd && previous_foreground!=hwnd;
        let hold=block_hide || native::interacting(hwnd) || self.pinned || focus_restore;
        // A restore from taskbar, tray, or relaunch is always allowed, even with fullscreen blocking.
        match self.phase {
            Phase::Hidden => {
                if settings.indicator && !full && self.indicator==0{self.indicator=native::indicator(g);}else if full||!settings.indicator{self.clear_indicator();}
                if self.pinned||focus_restore {self.transition(true,&settings,reduced,now);}
                else if edge&&!full {
                    let deadline=*self.deadline.get_or_insert(now+Duration::from_millis(settings.open_ms as u64));
                    if now>=deadline{self.transition(true,&settings,reduced,now);}else{ctx.request_repaint_after(deadline.saturating_duration_since(now));}
                }else{self.deadline=None;}
            }
            Phase::Visible|Phase::Pinned => {
                self.phase=if self.pinned{Phase::Pinned}else{Phase::Visible};
                if inside||hold {self.deadline=None;}else{
                    let deadline=*self.deadline.get_or_insert(now+Duration::from_millis(settings.hide_ms as u64));
                    if now>=deadline {self.transition(false,&settings,reduced,now);}else{ctx.request_repaint_after(deadline.saturating_duration_since(now));}
                }
            }
            Phase::Hiding if self.pinned||focus_restore||(!full&&(inside||block_hide||edge)) => self.transition(true,&settings,reduced,now),
            Phase::Revealing if full&&!self.pinned => self.transition(false,&settings,reduced,now),
            _=>{}
        }
        if let Some(m)=self.motion {
            let (x,done)=m.sample(now);let target=current.moved(x,g.visible.top);
            if !native::move_to(hwnd,target,self.phase==Phase::Revealing,false){self.suspend();self.issue=Some(Issue::NativeFailure);return false;}
            if let Some(s)=self.session.as_mut(){s.last=native::rect(hwnd).unwrap_or(target);}
            if done {
                let hiding=self.phase==Phase::Hiding;
                if hiding && native::rect(hwnd).is_none_or(|r|self.displays.iter().any(|m|m.rect.overlaps(r))) {
                    // Windows may clamp a top-level window to the visible desktop. Never
                    // suppress drawing unless it really is completely offscreen.
                    self.suspend();self.issue=Some(Issue::NativeFailure);self.retry_at=Some(now+Duration::from_secs(2));self.settings=Some(settings.clone());ctx.request_repaint_after(Duration::from_secs(2));return false;
                }
                self.motion=None;self.phase=if hiding{Phase::Hidden}else if self.pinned{Phase::Pinned}else{Phase::Visible};ctx.request_repaint();
            }
            else{ctx.request_repaint_after(Duration::from_millis(16));}
        }
        // Fallback for display changes and OS events. The probe wakes immediately on hit-test changes.
        if let Some(p)=&self.probe{p.set(Some(native::Target{hwnd,edge:g.edge_rect,visible:g.visible,hidden:self.hidden(),clip_mode,tick:now}));}
        ctx.request_repaint_after(Duration::from_secs(1));
        self.hidden()
    }
}
impl Drop for Controller {fn drop(&mut self){self.suspend();}}
#[cfg(target_os="windows")]
pub(super) fn recover_offscreen(hwnd:usize){native::recover_offscreen(hwnd);}

/// Query the same PID-checked HWND used by the docking controller.
#[cfg(target_os="windows")]
pub(super) fn native_minimized()->Option<bool>{native::minimized(native::hwnd())}

#[cfg(test)] mod tests {
    use super::*;
    fn monitor(id:&str,left:i32,right:i32)->Monitor {let rect=Rect{left,top:0,right,bottom:1080};Monitor{id:id.into(),label:id.into(),rect,work:rect,handle:1}}
    #[test] fn settings_default_and_legacy(){let s:Settings=serde_json::from_str("{}").unwrap();assert_eq!(s,Settings::default());assert!(!s.enabled);assert_eq!(s.activation_px,2);assert_eq!((s.open_ms,s.hide_ms,s.enter_ms,s.exit_ms),(0,150,80,80));assert!(s.indicator);assert!(!s.block_fullscreen);assert_eq!(serde_json::from_str::<Settings>(&serde_json::to_string(&s).unwrap()).unwrap(),s);}
    #[test] fn old_app_config_and_roundtrip() {
        let mut raw=serde_json::to_value(crate::UserConfig::default()).unwrap();
        raw.as_object_mut().unwrap().remove("edge_docking");
        let mut cfg:crate::UserConfig=serde_json::from_value(raw).unwrap();
        assert_eq!(cfg.edge_docking,Settings::default());
        cfg.edge_docking=Settings{enabled:true,edge:Edge::Left,monitor:Some("DISPLAY2".into()),activation_px:8,open_ms:250,hide_ms:750,enter_ms:300,exit_ms:400,indicator:true,block_fullscreen:false};
        let restored:crate::UserConfig=serde_json::from_str(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert_eq!(cfg.edge_docking,restored.edge_docking);
    }
    #[test] fn oversize_window_is_not_hidden() {
        let m=monitor("a",0,1920);let r=Rect{left:0,top:0,right:2100,bottom:800};
        assert_eq!(Geometry::new(r,&m,&[m.clone()],&Settings::default(),96).unwrap_err(),Issue::WindowTooLarge);
    }
    #[test] fn external_edge_is_offscreen_and_shared_edge_is_rejected(){let m=monitor("a",0,1920);let other=monitor("b",1920,3840);let r=Rect{left:50,top:20,right:950,bottom:700};let s=Settings::default();let g=Geometry::new(r,&m,&[m.clone()],&s,144).unwrap();assert_eq!(g.hidden.left,1920);assert!(!g.hidden.overlaps(m.rect));assert_eq!(g.sensitivity,3);assert_eq!(Geometry::new(r,&m,&[m.clone(),other],&s,96).unwrap_err(),Issue::UnsafeEdge);}
    #[test] fn left_edge_negative_coordinates(){let m=monitor("left",-1920,0);let r=Rect{left:-1700,top:100,right:-800,bottom:800};let s=Settings{edge:Edge::Left,..Settings::default()};let g=Geometry::new(r,&m,&[m.clone()],&s,96).unwrap();assert_eq!(g.edge,Edge::Left);assert!(g.visible.contains(-1920, g.visible.top));assert!(!g.visible.contains(g.visible.right, g.visible.top));assert_eq!(g.hidden.right,-1920);assert_eq!(g.visible.left,-1920);}
    #[test] fn full_work_area_and_resized_window_both_edges(){
        let m=monitor("main",0,1920);
        for edge in [Edge::Right,Edge::Left] {
            let s=Settings{edge,..Settings::default()};
            for r in [m.work,Rect{left:300,top:80,right:1100,bottom:820},Rect{left:100,top:40,right:1740,bottom:1000}] {
                let g=Geometry::new(r,&m,&[m.clone()],&s,96).unwrap();
                assert_eq!(g.visible.width(),r.width());assert_eq!(g.visible.height(),r.height());
                assert!(!g.hidden.overlaps(m.rect));
                assert_eq!(g.edge_rect.width(),2);
                if edge==Edge::Right{assert_eq!(g.visible.right,m.work.right);}else{assert_eq!(g.visible.left,m.work.left);}
            }
        }
    }
    #[test] fn smooth_motion_and_reversal(){let at=Instant::now();let m=Motion{start:100,end:500,at,duration:Duration::from_millis(200)};assert_eq!(m.sample(at),(100,false));assert_eq!(m.sample(at+Duration::from_millis(100)),(300,false));let reversed=Motion{start:300,end:100,at:at+Duration::from_millis(100),duration:Duration::from_millis(100)};assert_eq!(reversed.sample(at+Duration::from_millis(200)),(100,true));}
}

impl super::RunnerAutoApp {
    pub(super) fn draw_edge_docking_preferences(&mut self, ui: &mut egui::Ui) {
        use super::{i18n, style, save_config_checked, NotificationKind};
        let pal=self.pal;let locale=self.locale;
        let text=|key:&str|i18n::ui_text(locale,key);
        let mut next=self.config.edge_docking.clone();
        ui.label(style::caps_accent(&pal, &text("dock.title")));
        ui.add_space(style::SP_XS);
        style::row_card_frame(&pal).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.horizontal(|ui|{
                ui.vertical(|ui|{
                    ui.set_max_width((ui.available_width()-72.0).max(160.0));
                    ui.add(egui::Label::new(egui::RichText::new(text("dock.description")).font(style::sans(style::FS_12)).color(pal.text_secondary)).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    ui.add_enabled_ui(Controller::supported()||next.enabled,|ui|{style::toggle(ui,&pal,&mut next.enabled);});
                });
            });
            if !Controller::supported(){ui.label(style::body(&pal,&text("dock.unsupported")));}
            if next.enabled && Controller::supported(){
                ui.add_space(style::SP_SM);
                fn pair(ui:&mut egui::Ui, mut a:impl FnMut(&mut egui::Ui),mut b:impl FnMut(&mut egui::Ui)) {
                    if ui.available_width()>=580.0 {ui.columns(2,|columns|{a(&mut columns[0]);b(&mut columns[1]);});}
                    else {a(ui);ui.add_space(style::SP_XS);b(ui);}
                    ui.add_space(style::SP_XS);
                }
                let mut edge=next.edge;
                let options=[style::SelectOption::new(Edge::Right,text("dock.right")),style::SelectOption::new(Edge::Left,text("dock.left"))];
                let label=text(if edge==Edge::Right{"dock.right"}else{"dock.left"});
                let mut monitors=vec![style::SelectOption::new(None::<String>,text("dock.current_monitor"))];
                for m in self.edge_dock.monitors(){monitors.push(style::SelectOption::new(Some(m.id.clone()),m.label.clone()));}
                let selected=next.monitor.as_ref().and_then(|id|self.edge_dock.monitors().iter().find(|m|&m.id==id)).map(|m|m.label.clone()).unwrap_or_else(||text(if next.monitor.is_some(){"dock.missing_monitor"}else{"dock.current_monitor"}));
                pair(ui,|ui|{
                    ui.label(style::body(&pal,&text("dock.edge")));
                    let width=ui.available_width();style::select_menu(ui,&pal,"dock-edge",&mut edge,&label,&options,width);
                },|ui|{
                    ui.label(style::body(&pal,&text("dock.monitor")));
                    let width=ui.available_width();style::select_menu(ui,&pal,"dock-monitor",&mut next.monitor,&selected,&monitors,width);
                });
                next.edge=edge;
                fn value(ui:&mut egui::Ui,pal:&super::Palette,salt:&str,label:&str,current:&mut u16,choices:&[u16],unit:&str){
                    ui.add(egui::Label::new(style::body(pal,label)).wrap());
                    let mut values=choices.to_vec();if !values.contains(current){values.push(*current);values.sort_unstable();}
                    let options:Vec<_>=values.into_iter().map(|v|style::SelectOption::new(v,format!("{v} {unit}"))).collect();
                    let label=format!("{} {unit}",*current);
                    let width=ui.available_width();
                    style::select_menu(ui,pal,salt,current,&label,&options,width);
                    ui.add_space(style::SP_SM);
                }
                egui::CollapsingHeader::new(egui::RichText::new(text("dock.advanced")).font(style::mono(style::FS_12)).color(pal.text_secondary))
                    .id_salt("runnerauto_edge_docking_advanced").default_open(false).show(ui,|ui|{
                    pair(ui,|ui|value(ui,&pal,"dock-sensitivity",&text("dock.sensitivity"),&mut next.activation_px,&[1,2,3,4,6,8,12,16,24],"px"),
                        |ui|value(ui,&pal,"dock-open",&text("dock.open_delay"),&mut next.open_ms,&[0,50,100,150,250,400,500,750,1000,2000],"ms"));
                    pair(ui,|ui|value(ui,&pal,"dock-hide",&text("dock.hide_delay"),&mut next.hide_ms,&[0,150,300,500,750,1000,1500,2000,3000,5000],"ms"),
                        |ui|value(ui,&pal,"dock-enter",&text("dock.enter_duration"),&mut next.enter_ms,&[80,120,150,180,220,300,400,600,1000],"ms"));
                    fn toggle_row(ui:&mut egui::Ui,pal:&super::Palette,label:&str,v:&mut bool){
                        ui.horizontal(|ui|{ui.vertical(|ui|{ui.set_max_width((ui.available_width()-64.0).max(100.0));ui.add(egui::Label::new(style::body(pal,label)).wrap());});ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{style::toggle(ui,pal,v);});});
                    }
                    pair(ui,|ui|value(ui,&pal,"dock-exit",&text("dock.exit_duration"),&mut next.exit_ms,&[80,120,150,180,220,300,400,600,1000],"ms"),
                        |ui|toggle_row(ui,&pal,&text("dock.indicator"),&mut next.indicator));
                    toggle_row(ui,&pal,&text("dock.fullscreen"),&mut next.block_fullscreen);
                    toggle_row(ui,&pal,&text("dock.pin"),&mut self.edge_dock.pinned);
                });
                if let Some(issue)=self.edge_dock.issue {
                    let key=match issue{#[cfg(not(windows))] Issue::Unavailable=>"dock.unsupported",Issue::UnsafeEdge=>"dock.unsafe_edge",Issue::MissingMonitor=>"dock.missing_monitor",Issue::WindowTooLarge=>"dock.too_large",Issue::NativeFailure=>"dock.native_failure",Issue::WindowState=>"dock.window_state"};
                    ui.add_space(style::SP_SM);ui.add(egui::Label::new(style::body(&pal,&text(key))).wrap());
                }
            }
        });
        if next!=self.config.edge_docking {
            next.normalize();
            let previous=std::mem::replace(&mut self.config.edge_docking,next);
            match save_config_checked(&self.config){
                Ok(())=>{if !self.config.edge_docking.enabled{self.edge_dock.suspend();self.edge_dock.pinned=false;}ui.ctx().request_repaint();}
                Err(error)=>{self.config.edge_docking=previous;let message=format!("{}: {error:#}",text("dock.save_failed"));self.status=message.clone();self.notifications.push(NotificationKind::Warning,message);}
            }
        }
    }
}
