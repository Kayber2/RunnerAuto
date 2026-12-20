//! Read-only inventory of graphics DLLs in the measured process. Never load a DLL.
use super::{CloseHandle, OpenProcess, H};
use std::ptr::{null_mut,read_unaligned};

#[link(name="kernel32")]
extern "system" {
    fn K32EnumProcessModules(process:H, modules:*mut H, bytes:u32, needed:*mut u32)->i32;
    fn K32GetModuleFileNameExW(process:H,module:H,buf:*mut u16,len:u32)->u32;
}
#[link(name="version")]
extern "system" {
    fn GetFileVersionInfoSizeW(path:*const u16,ignored:*mut u32)->u32;
    fn GetFileVersionInfoW(path:*const u16,unused:u32,size:u32,buf:H)->i32;
    fn VerQueryValueW(buf:H,key:*const u16,value:*mut H,size:*mut u32)->i32;
}
fn file_version(path:&[u16])->Option<String>{
    if path.last()!=Some(&0){return None}
    unsafe {
        let size=GetFileVersionInfoSizeW(path.as_ptr(),null_mut());
        if !(52..=4194304).contains(&size){return None}
        let mut bytes=vec![0u32;(size as usize).div_ceil(4)];
        let data=bytes.as_mut_ptr().cast();
        if GetFileVersionInfoW(path.as_ptr(),0,size,data)==0{return None}
        let mut fixed:H=null_mut();
        let mut len=0;
        if VerQueryValueW(data,[92u16,0].as_ptr(),&mut fixed,&mut len)==0 || fixed.is_null() || len<52{return None}
        let info=fixed.cast::<u32>();
        if read_unaligned(info)!=0xfeef04bd{return None}
        let hi=read_unaligned(info.add(2));
        let lo=read_unaligned(info.add(3));
        Some(format!("{}.{}.{}.{}",hi>>16,hi&65535,lo>>16,lo&65535))
    }
}
fn known(name:&str)->bool{
    matches!(name,"nvngx_dlss.dll"|"nvngx_dlssg.dll"|"nvngx_dlssd.dll"|
        "libxess.dll"|"libxess_fg.dll"|"libxess_dx11.dll"|"amd_fidelityfx_dx12.dll"|
        "amd_fidelityfx_vk.dll"|"amd_fidelityfx_upscaler_dx12.dll"|"amd_fidelityfx_framegeneration_dx12.dll"|
        "amd_fidelityfx_loader_dx12.dll"|"ffx_fsr2_api_x64.dll"|"ffx_fsr3upscaler_x64.dll"|"ffx_fsr3_x64.dll")
}
pub(super) fn scan(pid:u32)->Vec<String>{
    let mut found=Vec::new();
    unsafe {
        let handle=OpenProcess(0x410,0,pid);
        if handle.is_null(){return found}
        let mut dlls=vec![null_mut();1024];
        let mut needed=0;
        if K32EnumProcessModules(handle,dlls.as_mut_ptr(),std::mem::size_of_val(dlls.as_slice()) as u32,&mut needed)!=0{
            let mut buf=[0u16;1024];
            for dll in dlls.into_iter().take(needed as usize/std::mem::size_of::<H>()){
                let n=K32GetModuleFileNameExW(handle,dll,buf.as_mut_ptr(),buf.len() as u32) as usize;
                if n==0 || n>=buf.len(){continue}
                buf[n]=0;
                let path=String::from_utf16_lossy(&buf[..n]);
                let name=path.rsplit('\\').next().unwrap_or_default().to_ascii_lowercase();
                if known(&name) && path.as_bytes().get(1)==Some(&b':'){
                    let version=file_version(&buf[..=n]).unwrap_or_else(||"—".into());
                    found.push(format!("{name}  {version}"));
                }
            }
        }
        CloseHandle(handle);
    }
    found.sort();
    found.dedup();
    found
}
#[cfg(test)]
#[test]
fn inventory_can_read_system_version(){
    let path:Vec<u16>=format!("{}\\System32\\kernel32.dll",std::env::var("SystemRoot").unwrap()).encode_utf16().chain([0]).collect();
    assert!(file_version(&path).is_some());
    assert!(!known("kernel32.dll"));
    assert!(known("nvngx_dlssg.dll"));
}
