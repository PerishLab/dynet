use socket2::Socket;

pub fn limit() -> std::io::Result<Option<u64>> {
    #[cfg(unix)]
    {
        let mut limit = std::mem::MaybeUninit::<libc::rlimit>::uninit();
        if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, limit.as_mut_ptr()) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Some(unsafe { limit.assume_init() }.rlim_cur))
    }
    #[cfg(not(unix))]
    Ok(None)
}

pub fn bind(socket: &Socket, mark: u32, six: bool) -> std::io::Result<()> {
    if mark == 0 {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    let _ = six;
    #[cfg(target_os = "linux")]
    let made = socket.set_mark(mark);
    #[cfg(windows)]
    let made = crate::windows::physical().and_then(|index| {
        use std::os::windows::io::AsRawSocket;
        crate::windows::unicast(socket.as_raw_socket(), index, six)
    });
    #[cfg(target_os = "macos")]
    let made = crate::macos::physical().and_then(|index| match six {
        true => socket.bind_device_by_index_v6(Some(index)),
        false => socket.bind_device_by_index_v4(Some(index)),
    });
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    let made = {
        let _ = socket;
        Err::<(), _>(std::io::Error::from(std::io::ErrorKind::Unsupported))
    };
    made
}
