// SPDX-License-Identifier: GPL-2.0-or-later
//! Native zero-GC SRTLA v2 UDP bonding router for Android ARM64.
//! - Uses Linux poll(2) + non-blocking UDP sockets + SO_SNDBUF/SO_RCVBUF (512 KiB).
//! - Binds remote sockets directly via android_setsocknetwork(net_handle, fd).
//! - Zero heap allocations in packet hot loop, SRT NAK congestion backoff, eventfd wakeup.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};

const AF_INET: i32 = 2;
const AF_INET6: i32 = 10;
const SOCK_DGRAM: i32 = 2;
const SOCK_NONBLOCK: i32 = 0o4000;
const SOCK_CLOEXEC: i32 = 0o2000000;
const SOL_SOCKET: i32 = 1;
const SO_SNDBUF: i32 = 7;
const SO_RCVBUF: i32 = 8;
const CLOCK_MONOTONIC: i32 = 1;
const POLLIN: i16 = 0x0001;
const EFD_NONBLOCK: i32 = 0o4000;
const EFD_CLOEXEC: i32 = 0o2000000;
const EINTR: i32 = 4;
const EAGAIN: i32 = 11;
const ENOBUFS: i32 = 105;
const RTLD_DEFAULT: *mut c_void = ptr::null_mut();

const SRTLA_REG1: u16 = 0x9200;
const SRTLA_REG2: u16 = 0x9201;
const SRTLA_REG3: u16 = 0x9202;
const SRTLA_KEEP: u16 = 0x9000;
const SRTLA_ACK: u16 = 0x9100;
const SRT_NAK: u16 = 0x8003;

#[repr(C)]
#[derive(Clone, Copy)]
struct SockAddrIn {
    sin_family: u16,
    sin_port: u16,
    sin_addr: u32,
    sin_zero: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SockAddrIn6 {
    sin6_family: u16,
    sin6_port: u16,
    sin6_flowinfo: u32,
    sin6_addr: [u8; 16],
    sin6_scope_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TimeSpec {
    tv_sec: i64,
    tv_nsec: i64,
}

extern "C" {
    fn malloc(size: usize) -> *mut u8;
    fn free(ptr: *mut u8);
    fn socket(domain: i32, ty: i32, proto: i32) -> i32;
    fn bind(fd: i32, addr: *const c_void, len: u32) -> i32;
    fn connect(fd: i32, addr: *const c_void, len: u32) -> i32;
    fn getsockname(fd: i32, addr: *mut c_void, len: *mut u32) -> i32;
    fn setsockopt(fd: i32, level: i32, optname: i32, optval: *const c_void, optlen: u32) -> i32;
    fn recv(fd: i32, buf: *mut c_void, len: usize, flags: i32) -> isize;
    fn recvfrom(
        fd: i32,
        buf: *mut c_void,
        len: usize,
        flags: i32,
        src_addr: *mut c_void,
        addrlen: *mut u32,
    ) -> isize;
    fn send(fd: i32, buf: *const c_void, len: usize, flags: i32) -> isize;
    fn sendto(
        fd: i32,
        buf: *const c_void,
        len: usize,
        flags: i32,
        dst_addr: *const c_void,
        addrlen: u32,
    ) -> isize;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: i32, buf: *const c_void, count: usize) -> isize;
    fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
    fn eventfd(initval: u32, flags: i32) -> i32;
    fn clock_gettime(clk_id: i32, tp: *mut TimeSpec) -> i32;
    fn getrandom(buf: *mut c_void, buflen: usize, flags: u32) -> isize;
    fn dlsym(handle: *mut c_void, symbol: *const u8) -> *mut c_void;
    fn pthread_create(
        thread: *mut usize,
        attr: *const c_void,
        start_routine: extern "C" fn(*mut c_void) -> *mut c_void,
        arg: *mut c_void,
    ) -> i32;
    fn pthread_join(thread: usize, retval: *mut *mut c_void) -> i32;
    fn __errno() -> *mut i32;
}

#[inline]
unsafe fn last_errno() -> i32 {
    let p = __errno();
    if p.is_null() { 0 } else { *p }
}

type AndroidSetSockNetworkFn = unsafe extern "C" fn(u64, i32) -> i32;

#[derive(Clone, Copy)]
struct RouteSpec {
    gen: u32,
    net_handle: u64,
    ip: [u8; 16],
    ip_len: u8, // 0=none, 4=IPv4, 16=IPv6
    port: u16,
}

struct Link {
    fd: i32,
    applied_gen: u32,
    ready: bool,
    received_ms: i64,
    sent_ms: i64,
    outstanding: i32,
    window: i32,
}

impl Link {
    fn new() -> Self {
        Self {
            fd: -1,
            applied_gen: 0,
            ready: false,
            received_ms: 0,
            sent_ms: 0,
            outstanding: 0,
            window: 64,
        }
    }

    unsafe fn reset(&mut self) {
        if self.fd >= 0 {
            close(self.fd);
            self.fd = -1;
        }
        self.ready = false;
        self.outstanding = 0;
        self.window = 64;
    }
}

pub struct ObsRustSrtla {
    local_fd: i32,
    wake_fd: i32,
    local_port: i32,
    thread: AtomicUsize,
    thread_started: AtomicBool,
    closed: AtomicBool,
    active_paths: AtomicI32,
    // Spinlock-guarded route slots wrapped in UnsafeCell to avoid aliasing UB with &ObsRustSrtla
    route_lock: AtomicU32,
    routes: UnsafeCell<[RouteSpec; 2]>,
    set_sock_net: Option<AndroidSetSockNetworkFn>,
}

unsafe fn now_ms() -> i64 {
    let mut ts = TimeSpec { tv_sec: 0, tv_nsec: 0 };
    clock_gettime(CLOCK_MONOTONIC, &mut ts);
    ts.tv_sec * 1000 + ts.tv_nsec / 1_000_000
}

unsafe fn fill_random(dst: &mut [u8]) {
    let mut off = 0usize;
    while off < dst.len() {
        let r = getrandom(dst.as_mut_ptr().add(off) as *mut c_void, dst.len() - off, 0);
        if r > 0 {
            off += r as usize;
        } else {
            // Fallback PRNG seeded from monotonic clock
            let mut s = (now_ms() as u64) ^ 0x9e3779b97f4a7c15;
            for b in &mut dst[off..] {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                *b = s as u8;
            }
            break;
        }
    }
}

unsafe fn tune_udp_buffers(fd: i32) {
    let sz: i32 = 512 * 1024;
    setsockopt(fd, SOL_SOCKET, SO_SNDBUF, &sz as *const i32 as *const c_void, 4);
    setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &sz as *const i32 as *const c_void, 4);
}

impl ObsRustSrtla {
    fn lock_routes(&self) {
        while self
            .route_lock
            .compare_exchange_weak(0, 1, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
    }

    fn unlock_routes(&self) {
        self.route_lock.store(0, Ordering::Release);
    }

    fn snapshot_routes(&self) -> [RouteSpec; 2] {
        self.lock_routes();
        let copy = unsafe { *self.routes.get() };
        self.unlock_routes();
        copy
    }

    unsafe fn wake(&self) {
        let val: u64 = 1;
        let _ = write(self.wake_fd, &val as *const u64 as *const c_void, 8);
    }
}

unsafe fn send_control(fd: i32, msg_type: u16, group: &[u8; 256]) {
    if fd < 0 {
        return;
    }
    let mut pkt = [0u8; 258];
    pkt[0] = (msg_type >> 8) as u8;
    pkt[1] = (msg_type & 0xFF) as u8;
    let len = if msg_type == SRTLA_KEEP {
        2
    } else {
        pkt[2..258].copy_from_slice(group);
        258
    };
    let _ = send(fd, pkt.as_ptr() as *const c_void, len, 0);
}

unsafe fn open_route_socket(spec: &RouteSpec, binder: Option<AndroidSetSockNetworkFn>) -> i32 {
    if spec.ip_len != 4 && spec.ip_len != 16 {
        return -1;
    }
    let domain = if spec.ip_len == 4 { AF_INET } else { AF_INET6 };
    let fd = socket(domain, SOCK_DGRAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if fd < 0 {
        return -1;
    }
    tune_udp_buffers(fd);
    if spec.net_handle != 0 {
        if let Some(bind_fn) = binder {
            if bind_fn(spec.net_handle, fd) != 0 {
                close(fd);
                return -1;
            }
        }
    }
    let rc = if spec.ip_len == 4 {
        let sa = SockAddrIn {
            sin_family: AF_INET as u16,
            sin_port: spec.port.to_be(),
            sin_addr: u32::from_ne_bytes([spec.ip[0], spec.ip[1], spec.ip[2], spec.ip[3]]),
            sin_zero: [0; 8],
        };
        connect(fd, &sa as *const SockAddrIn as *const c_void, core::mem::size_of::<SockAddrIn>() as u32)
    } else {
        let sa6 = SockAddrIn6 {
            sin6_family: AF_INET6 as u16,
            sin6_port: spec.port.to_be(),
            sin6_flowinfo: 0,
            sin6_addr: spec.ip,
            sin6_scope_id: 0,
        };
        connect(fd, &sa6 as *const SockAddrIn6 as *const c_void, core::mem::size_of::<SockAddrIn6>() as u32)
    };
    if rc != 0 {
        close(fd);
        return -1;
    }
    fd
}

extern "C" fn srtla_worker(arg: *mut c_void) -> *mut c_void {
    unsafe {
        let s = &*(arg as *const ObsRustSrtla);
        let mut links = [Link::new(), Link::new()];
        let mut group = [0u8; 256];
        fill_random(&mut group);

        let mut registered = false;
        let mut reg_path = 0usize;
        let mut turn = 0usize;
        let mut last_reply_ms = 0i64;
        let mut next_refresh_ms = 0i64;
        let mut encoder_addr = SockAddrIn {
            sin_family: 0,
            sin_port: 0,
            sin_addr: 0,
            sin_zero: [0; 8],
        };
        let mut has_encoder = false;
        let mut last_enc_ms = 0i64;
        let mut buf = [0u8; 2048];

        while !s.closed.load(Ordering::Acquire) {
            let now = now_ms();
            let routes = s.snapshot_routes();
            let routes_changed =
                routes[0].gen != links[0].applied_gen || routes[1].gen != links[1].applied_gen;

            if now >= next_refresh_ms || routes_changed {
                if registered && now - last_reply_ms > 7000 {
                    registered = false;
                    fill_random(&mut group);
                    links[0].reset();
                    links[1].reset();
                }
                if !registered {
                    reg_path = 1 - reg_path;
                }
                let mut requested = false;
                for j in 0..2 {
                    let idx = (j + reg_path) & 1;
                    let l = &mut links[idx];
                    let r = &routes[idx];
                    if r.gen != l.applied_gen {
                        l.reset();
                        l.applied_gen = r.gen;
                        l.sent_ms = 0;
                    }
                    if r.ip_len == 0 {
                        continue;
                    }
                    if l.fd < 0 {
                        if now - l.sent_ms < 1000 {
                            continue;
                        }
                        l.fd = open_route_socket(r, s.set_sock_net);
                        l.sent_ms = if l.fd >= 0 { 0 } else { now };
                        if l.fd < 0 {
                            continue;
                        }
                    }
                    if l.ready && now - l.received_ms > 3000 {
                        l.ready = false;
                    }
                    if now - l.sent_ms < 1000 {
                        continue;
                    }
                    if l.ready {
                        send_control(l.fd, SRTLA_KEEP, &group);
                    } else if registered {
                        send_control(l.fd, SRTLA_REG2, &group);
                    } else if !requested {
                        send_control(l.fd, SRTLA_REG1, &group);
                        requested = true;
                    }
                    l.sent_ms = now;
                }
                let active = (if links[0].ready { 1 } else { 0 }) + (if links[1].ready { 1 } else { 0 });
                s.active_paths.store(active, Ordering::Relaxed);
                next_refresh_ms = now + 1000;
            }

            let mut pfds = [
                PollFd { fd: s.wake_fd, events: POLLIN, revents: 0 },
                PollFd { fd: s.local_fd, events: POLLIN, revents: 0 },
                PollFd { fd: links[0].fd, events: POLLIN, revents: 0 },
                PollFd { fd: links[1].fd, events: POLLIN, revents: 0 },
            ];
            let wait_ms = (next_refresh_ms - now_ms()).clamp(1, 1000) as i32;
            let rc = poll(pfds.as_mut_ptr(), pfds.len(), wait_ms);
            if rc <= 0 {
                continue;
            }

            // Drain wake_fd
            if (pfds[0].revents & POLLIN) != 0 {
                let mut sink = 0u64;
                let _ = read(s.wake_fd, &mut sink as *mut u64 as *mut c_void, 8);
            }

            // Upstream: local SRT encoder -> best ready SRTLA link (zero heap allocs!)
            if (pfds[1].revents & POLLIN) != 0 {
                for _ in 0..64 {
                    let mut src = SockAddrIn {
                        sin_family: 0,
                        sin_port: 0,
                        sin_addr: 0,
                        sin_zero: [0; 8],
                    };
                    let mut slen = core::mem::size_of::<SockAddrIn>() as u32;
                    let n = recvfrom(
                        s.local_fd,
                        buf.as_mut_ptr() as *mut c_void,
                        buf.len(),
                        0,
                        &mut src as *mut SockAddrIn as *mut c_void,
                        &mut slen,
                    );
                    if n < 16 {
                        if n < 0 {
                            break;
                        }
                        continue;
                    }
                    let tx_now = now_ms();
                    if !has_encoder || tx_now - last_enc_ms > 2000 {
                        encoder_addr = src;
                        has_encoder = true;
                    } else if src.sin_port != encoder_addr.sin_port || src.sin_addr != encoder_addr.sin_addr {
                        continue;
                    }
                    last_enc_ms = tx_now;
                    let a_idx = turn;
                    let b_idx = 1 - turn;
                    turn = b_idx;
                    let sel = if !links[a_idx].ready
                        || (links[b_idx].ready
                            && links[b_idx].outstanding + 12 < links[a_idx].outstanding
                            && links[b_idx].outstanding < links[b_idx].window)
                    {
                        b_idx
                    } else {
                        a_idx
                    };
                    let l = &mut links[sel];
                    if !l.ready || l.fd < 0 {
                        continue;
                    }
                    let is_data = (buf[0] & 0x80) == 0;
                    let sent = send(l.fd, buf.as_ptr() as *const c_void, n as usize, 0);
                    if sent > 0 {
                        if is_data {
                            l.outstanding = (l.outstanding + 1).min(128);
                        }
                    } else if sent < 0 {
                        let err = last_errno();
                        if err != EAGAIN && err != EINTR && err != ENOBUFS {
                            l.reset();
                        }
                    }
                }
            }

            // Downstream: SRTLA links -> local SRT encoder (recv() without sockaddr alloc!)
            let rx_now = now_ms();
            for idx in 0..2 {
                if (pfds[2 + idx].revents & POLLIN) == 0 || links[idx].fd < 0 {
                    continue;
                }
                for _ in 0..64 {
                    let fd = links[idx].fd;
                    if fd < 0 {
                        break;
                    }
                    let n = recv(fd, buf.as_mut_ptr() as *mut c_void, buf.len(), 0);
                    if n < 2 {
                        break;
                    }
                    let mtype = u16::from_be_bytes([buf[0], buf[1]]);
                    if mtype == SRTLA_REG2 && !registered && n == 258 {
                        if buf[2..130] == group[0..128] {
                            group.copy_from_slice(&buf[2..258]);
                            registered = true;
                            last_reply_ms = rx_now;
                            links[0].sent_ms = 0;
                            links[1].sent_ms = 0;
                            next_refresh_ms = 0;
                        }
                        continue;
                    }
                    if !registered {
                        continue;
                    }
                    if mtype == SRTLA_REG3 {
                        links[idx].ready = true;
                        links[idx].outstanding = 0;
                        links[idx].window = 64;
                        let active = (if links[0].ready { 1 } else { 0 })
                            + (if links[1].ready { 1 } else { 0 });
                        s.active_paths.store(active, Ordering::Relaxed);
                    }
                    if !links[idx].ready {
                        continue;
                    }
                    links[idx].received_ms = rx_now;
                    last_reply_ms = rx_now;
                    if mtype == SRTLA_ACK {
                        let acked = ((n as i32) - 4) / 4;
                        if acked > 0 {
                            links[idx].outstanding = (links[idx].outstanding - acked).max(0);
                            links[idx].window = (links[idx].window + 1).min(128);
                        }
                    } else if mtype == SRT_NAK {
                        // SRT NAK congestion backoff on the degraded path
                        links[idx].window = (links[idx].window / 2).max(16);
                    }
                    if mtype >= SRTLA_KEEP || n < 16 || !has_encoder {
                        continue;
                    }
                    let _ = sendto(
                        s.local_fd,
                        buf.as_ptr() as *const c_void,
                        n as usize,
                        0,
                        &encoder_addr as *const SockAddrIn as *const c_void,
                        core::mem::size_of::<SockAddrIn>() as u32,
                    );
                }
            }
        }

        s.active_paths.store(0, Ordering::Relaxed);
        links[0].reset();
        links[1].reset();
    }
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_srtla_create() -> *mut ObsRustSrtla {
    let local_fd = socket(AF_INET, SOCK_DGRAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if local_fd < 0 {
        return ptr::null_mut();
    }
    tune_udp_buffers(local_fd);
    let mut sa = SockAddrIn {
        sin_family: AF_INET as u16,
        sin_port: 0,
        sin_addr: u32::from_be_bytes([127, 0, 0, 1]).to_be(),
        sin_zero: [0; 8],
    };
    if bind(local_fd, &sa as *const SockAddrIn as *const c_void, core::mem::size_of::<SockAddrIn>() as u32) != 0 {
        close(local_fd);
        return ptr::null_mut();
    }
    let mut slen = core::mem::size_of::<SockAddrIn>() as u32;
    if getsockname(local_fd, &mut sa as *mut SockAddrIn as *mut c_void, &mut slen) != 0 {
        close(local_fd);
        return ptr::null_mut();
    }
    let local_port = u16::from_be(sa.sin_port) as i32;
    let wake_fd = eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC);
    if wake_fd < 0 {
        close(local_fd);
        return ptr::null_mut();
    }

    let sym = dlsym(RTLD_DEFAULT, b"android_setsocknetwork\0".as_ptr());
    let set_sock_net: Option<AndroidSetSockNetworkFn> = if sym.is_null() {
        None
    } else {
        Some(core::mem::transmute(sym))
    };

    let p = malloc(core::mem::size_of::<ObsRustSrtla>()) as *mut ObsRustSrtla;
    if p.is_null() {
        close(wake_fd);
        close(local_fd);
        return ptr::null_mut();
    }
    let empty_route = RouteSpec { gen: 0, net_handle: 0, ip: [0; 16], ip_len: 0, port: 0 };
    ptr::write(
        p,
        ObsRustSrtla {
            local_fd,
            wake_fd,
            local_port,
            thread: AtomicUsize::new(0),
            thread_started: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            active_paths: AtomicI32::new(0),
            route_lock: AtomicU32::new(0),
            routes: UnsafeCell::new([empty_route, empty_route]),
            set_sock_net,
        },
    );

    let mut tid = 0usize;
    if pthread_create(&mut tid, ptr::null(), srtla_worker, p as *mut c_void) != 0 {
        close(wake_fd);
        close(local_fd);
        free(p as *mut u8);
        return ptr::null_mut();
    }
    (*p).thread.store(tid, Ordering::Release);
    (*p).thread_started.store(true, Ordering::Release);
    p
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_srtla_port(s: *const ObsRustSrtla) -> i32 {
    if s.is_null() { 0 } else { (*s).local_port }
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_srtla_active_paths(s: *const ObsRustSrtla) -> i32 {
    if s.is_null() { 0 } else { (*s).active_paths.load(Ordering::Relaxed) }
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_srtla_set_route(
    s: *mut ObsRustSrtla,
    index: i32,
    net_handle: i64,
    ip_bytes: *const u8,
    ip_len: usize,
    port: u16,
) -> bool {
    if s.is_null() || index < 0 || index > 1 {
        return false;
    }
    let r = &*s;
    let idx = index as usize;
    r.lock_routes();
    let routes = &mut *r.routes.get();
    let next_gen = routes[idx].gen.wrapping_add(1).max(1);
    if ip_bytes.is_null() || (ip_len != 4 && ip_len != 16) || port == 0 {
        routes[idx] = RouteSpec { gen: next_gen, net_handle: 0, ip: [0; 16], ip_len: 0, port: 0 };
    } else {
        let mut ip = [0u8; 16];
        ptr::copy_nonoverlapping(ip_bytes, ip.as_mut_ptr(), ip_len);
        routes[idx] = RouteSpec {
            gen: next_gen,
            net_handle: net_handle as u64,
            ip,
            ip_len: ip_len as u8,
            port,
        };
    }
    r.unlock_routes();
    r.wake();
    true
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_srtla_destroy(s: *mut ObsRustSrtla) {
    if s.is_null() {
        return;
    }
    {
        let r = &*s;
        r.closed.store(true, Ordering::Release);
        r.wake();
        if r.thread_started.swap(false, Ordering::AcqRel) {
            let tid = r.thread.load(Ordering::Acquire);
            if tid != 0 {
                let _ = pthread_join(tid, ptr::null_mut());
            }
        }
        if r.wake_fd >= 0 {
            close(r.wake_fd);
        }
        if r.local_fd >= 0 {
            close(r.local_fd);
        }
    }
    free(s as *mut u8);
}
