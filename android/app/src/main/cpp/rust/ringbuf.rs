// SPDX-License-Identifier: GPL-2.0-or-later
use core::ptr;

extern "C" {
    fn malloc(size: usize) -> *mut u8;
    fn free(ptr: *mut u8);
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObsRustRingStats {
    pub packet_count: usize,
    pub total_bytes: usize,
    pub duration_us: i64,
    pub latest_video_pts_us: i64,
    pub gop_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObsRustSnapPacket {
    pub offset: usize,
    pub size: u32,
    pub flags: u32, // bit 0 = is_audio, bit 1 = keyframe
    pub pts_us: i64,
    pub dts_us: i64,
    pub tb_num: i32,
    pub tb_den: i32,
    pub track: i32,
}

#[repr(C)]
pub struct ObsRustSnapshot {
    pub payload: *mut u8,
    pub payload_bytes: usize,
    pub packets: *mut ObsRustSnapPacket,
    pub packet_count: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObsRustAnnexBSplit {
    pub sps_off: usize,
    pub sps_len: usize,
    pub pps_off: usize,
    pub pps_len: usize,
}

#[derive(Clone, Copy)]
struct Meta {
    arena_off: usize,
    size: u32,
    flags: u32, // bit 0 = is_audio, bit 1 = keyframe
    pts_us: i64,
    dts_us: i64,
    tb_num: i32,
    tb_den: i32,
    track: i32,
    seq: u64,
}

#[derive(Clone, Copy)]
struct GopEntry {
    seq: u64,
    pts_us: i64,
}

const FLAG_AUDIO: u32 = 1;
const FLAG_KEYFRAME: u32 = 2;

/// Contiguous circular byte arena + metadata ring + O(1) GOP index.
/// Replaces three separate C++ std::deque<shared_ptr<vector>> ring buffers:
/// - Zero per-packet heap fragmentation (eliminates up to 36k small allocs).
/// - Strict RAM byte cap + O(1) GOP-aligned time & byte eviction.
/// - O(1) stats (duration_us, total_bytes, packet_count).
/// - Uses bionic malloc/free directly (zero libstd bloat, 100% Scudo M_PURGE compatible).
pub struct ObsRustRing {
    // Contiguous circular byte arena
    arena: *mut u8,
    arena_cap: usize,
    arena_head: usize,
    arena_tail: usize,
    arena_wrap_end: usize, // logical end when tail wrapped before arena_cap

    // Circular packet metadata ring
    meta: *mut Meta,
    meta_cap: usize,
    meta_head: usize,
    meta_len: usize,
    next_seq: u64,

    // Circular GOP keyframe index ring (for O(1) GOP eviction & clip seek)
    gops: *mut GopEntry,
    gop_cap: usize,
    gop_head: usize,
    gop_len: usize,

    // Limits & O(1) counters
    max_bytes: usize,
    max_packets: usize,
    max_duration_us: i64,
    total_payload_bytes: usize,
    first_video_pts_us: i64,
    last_video_pts_us: i64,
    has_video: bool,
}

impl ObsRustRing {
    #[inline]
    fn meta_at(&self, logical_idx: usize) -> &Meta {
        let slot = (self.meta_head + logical_idx) % self.meta_cap;
        unsafe { &*self.meta.add(slot) }
    }

    #[inline]
    fn gop_at(&self, logical_idx: usize) -> &GopEntry {
        let slot = (self.gop_head + logical_idx) % self.gop_cap;
        unsafe { &*self.gops.add(slot) }
    }

    fn reset_empty(&mut self) {
        self.arena_head = 0;
        self.arena_tail = 0;
        self.arena_wrap_end = 0;
        self.meta_head = 0;
        self.meta_len = 0;
        self.gop_head = 0;
        self.gop_len = 0;
        self.total_payload_bytes = 0;
        self.first_video_pts_us = 0;
        self.last_video_pts_us = 0;
        self.has_video = false;
    }

    unsafe fn ensure_meta_cap(&mut self, needed: usize) -> bool {
        if needed <= self.meta_cap {
            return true;
        }
        let mut new_cap = if self.meta_cap == 0 { 256 } else { self.meta_cap * 2 };
        while new_cap < needed {
            new_cap = new_cap.saturating_mul(2);
        }
        let bytes = match new_cap.checked_mul(core::mem::size_of::<Meta>()) {
            Some(b) => b,
            None => return false,
        };
        let new_ptr = malloc(bytes) as *mut Meta;
        if new_ptr.is_null() {
            return false;
        }
        if self.meta_len > 0 {
            let first_part = self.meta_len.min(self.meta_cap - self.meta_head);
            ptr::copy_nonoverlapping(self.meta.add(self.meta_head), new_ptr, first_part);
            if self.meta_len > first_part {
                ptr::copy_nonoverlapping(self.meta, new_ptr.add(first_part), self.meta_len - first_part);
            }
        }
        if !self.meta.is_null() {
            free(self.meta as *mut u8);
        }
        self.meta = new_ptr;
        self.meta_cap = new_cap;
        self.meta_head = 0;
        true
    }

    unsafe fn ensure_gop_cap(&mut self, needed: usize) -> bool {
        if needed <= self.gop_cap {
            return true;
        }
        let mut new_cap = if self.gop_cap == 0 { 64 } else { self.gop_cap * 2 };
        while new_cap < needed {
            new_cap = new_cap.saturating_mul(2);
        }
        let bytes = match new_cap.checked_mul(core::mem::size_of::<GopEntry>()) {
            Some(b) => b,
            None => return false,
        };
        let new_ptr = malloc(bytes) as *mut GopEntry;
        if new_ptr.is_null() {
            return false;
        }
        if self.gop_len > 0 {
            let first_part = self.gop_len.min(self.gop_cap - self.gop_head);
            ptr::copy_nonoverlapping(self.gops.add(self.gop_head), new_ptr, first_part);
            if self.gop_len > first_part {
                ptr::copy_nonoverlapping(self.gops, new_ptr.add(first_part), self.gop_len - first_part);
            }
        }
        if !self.gops.is_null() {
            free(self.gops as *mut u8);
        }
        self.gops = new_ptr;
        self.gop_cap = new_cap;
        self.gop_head = 0;
        true
    }

    /// Pop exactly one packet from the front and keep arena_head + gop index consistent in O(1).
    fn pop_front_one(&mut self) {
        if self.meta_len == 0 {
            return;
        }
        let front = *self.meta_at(0);
        self.meta_head = (self.meta_head + 1) % self.meta_cap;
        self.meta_len -= 1;
        let sz = front.size as usize;
        self.total_payload_bytes = self.total_payload_bytes.saturating_sub(sz);

        if self.gop_len > 0 && self.gop_at(0).seq == front.seq {
            self.gop_head = (self.gop_head + 1) % self.gop_cap;
            self.gop_len -= 1;
        }

        if self.meta_len == 0 {
            self.reset_empty();
            return;
        }

        // Advance arena_head to next packet's exact offset
        let next = *self.meta_at(0);
        if next.arena_off < self.arena_head {
            // Wrapped back to start of arena
            self.arena_wrap_end = 0;
        }
        self.arena_head = next.arena_off;

        // Maintain O(1) first_video_pts_us: if front was video, update from next GOP or next few packets
        if (front.flags & FLAG_AUDIO) == 0 {
            if self.gop_len > 0 {
                // First video packet is at or before gop[0]; scan at most until first video packet
                // (usually 0..3 audio packets ahead of a keyframe after GOP eviction).
                let mut found = false;
                let scan = self.meta_len.min(32);
                for i in 0..scan {
                    let m = self.meta_at(i);
                    if (m.flags & FLAG_AUDIO) == 0 {
                        self.first_video_pts_us = m.pts_us;
                        found = true;
                        break;
                    }
                }
                if !found {
                    self.first_video_pts_us = self.gop_at(0).pts_us;
                }
            } else {
                let mut found = false;
                for i in 0..self.meta_len {
                    let m = self.meta_at(i);
                    if (m.flags & FLAG_AUDIO) == 0 {
                        self.first_video_pts_us = m.pts_us;
                        found = true;
                        break;
                    }
                }
                if !found {
                    self.has_video = false;
                    self.first_video_pts_us = 0;
                    self.last_video_pts_us = 0;
                }
            }
        }
    }

    /// Evict oldest entire GOP (up to gop[1].seq) in O(1) amortized!
    fn evict_oldest_gop(&mut self) -> bool {
        if self.gop_len < 2 {
            return false;
        }
        let target_seq = self.gop_at(1).seq;
        while self.meta_len > 1 && self.meta_at(0).seq < target_seq {
            self.pop_front_one();
        }
        true
    }

    /// Check if `need` contiguous bytes can be placed in the arena without overwriting live data.
    fn arena_try_alloc(&mut self, need: usize) -> Option<usize> {
        if self.arena_cap < need {
            return None;
        }
        if self.meta_len == 0 {
            self.arena_head = 0;
            self.arena_tail = need;
            self.arena_wrap_end = 0;
            return Some(0);
        }
        if self.arena_tail >= self.arena_head && self.arena_wrap_end == 0 {
            // Contiguous live range is [head .. tail)
            if self.arena_tail + need <= self.arena_cap {
                let off = self.arena_tail;
                self.arena_tail += need;
                return Some(off);
            }
            // Try wrapping to offset 0 if [0 .. head) has space
            if need <= self.arena_head {
                self.arena_wrap_end = self.arena_tail;
                self.arena_tail = need;
                return Some(0);
            }
            return None;
        } else {
            // Wrapped: live data in [head .. wrap_end) and [0 .. tail)
            if self.arena_tail + need <= self.arena_head {
                let off = self.arena_tail;
                self.arena_tail += need;
                return Some(off);
            }
            return None;
        }
    }

    /// Grow the contiguous byte arena up to max_bytes + 512 KiB headroom, compacting live packets linearly.
    unsafe fn grow_arena(&mut self, min_needed_extra: usize) -> bool {
        let cap_ceiling = self.max_bytes.saturating_add(512 * 1024);
        let required = self.total_payload_bytes.saturating_add(min_needed_extra);
        if required > cap_ceiling {
            return false;
        }
        let mut new_cap = if self.arena_cap == 0 {
            (2 * 1024 * 1024).max(required)
        } else {
            self.arena_cap.saturating_mul(2).max(required)
        };
        if new_cap > cap_ceiling {
            new_cap = cap_ceiling;
        }
        if new_cap <= self.arena_cap {
            return false;
        }
        let new_arena = malloc(new_cap);
        if new_arena.is_null() {
            return false;
        }
        let mut dst_off = 0usize;
        for i in 0..self.meta_len {
            let slot = (self.meta_head + i) % self.meta_cap;
            let m = &mut *self.meta.add(slot);
            let sz = m.size as usize;
            if sz > 0 {
                ptr::copy_nonoverlapping(self.arena.add(m.arena_off), new_arena.add(dst_off), sz);
            }
            m.arena_off = dst_off;
            dst_off += sz;
        }
        if !self.arena.is_null() {
            free(self.arena);
        }
        self.arena = new_arena;
        self.arena_cap = new_cap;
        self.arena_head = 0;
        self.arena_tail = dst_off;
        self.arena_wrap_end = 0;
        true
    }

    /// Shrink an oversized contiguous arena after memory-budget reduction so RSS is actually reclaimed.
    unsafe fn shrink_arena_if_oversized(&mut self) {
        if self.arena.is_null() {
            return;
        }
        if self.meta_len == 0 {
            if self.arena_cap > 4 * 1024 * 1024 {
                free(self.arena);
                self.arena = ptr::null_mut();
                self.arena_cap = 0;
                self.arena_head = 0;
                self.arena_tail = 0;
                self.arena_wrap_end = 0;
            }
            return;
        }
        let target_cap = self
            .max_bytes
            .saturating_add(512 * 1024)
            .max(self.total_payload_bytes.saturating_add(256 * 1024));
        if self.arena_cap <= target_cap.saturating_add(4 * 1024 * 1024) {
            return;
        }
        let new_arena = malloc(target_cap);
        if new_arena.is_null() {
            return;
        }
        let mut dst_off = 0usize;
        for i in 0..self.meta_len {
            let slot = (self.meta_head + i) % self.meta_cap;
            let m = &mut *self.meta.add(slot);
            let sz = m.size as usize;
            if sz > 0 {
                ptr::copy_nonoverlapping(self.arena.add(m.arena_off), new_arena.add(dst_off), sz);
            }
            m.arena_off = dst_off;
            dst_off += sz;
        }
        free(self.arena);
        self.arena = new_arena;
        self.arena_cap = target_cap;
        self.arena_head = 0;
        self.arena_tail = dst_off;
        self.arena_wrap_end = 0;
    }

    fn prune(&mut self) {
        // 1. O(1) time-window pruning aligned to video keyframes (keeps GOP starting <= cutoff)
        if self.has_video && self.max_duration_us > 0 {
            let cutoff = self.last_video_pts_us.saturating_sub(self.max_duration_us);
            while self.gop_len >= 2 && self.gop_at(1).pts_us <= cutoff {
                if !self.evict_oldest_gop() {
                    break;
                }
            }
        }
        // 2. Strict RAM byte limit & packet count limit (GOP-aligned first, then packet-level)
        while self.meta_len > 1
            && (self.total_payload_bytes > self.max_bytes || self.meta_len > self.max_packets)
        {
            if !self.evict_oldest_gop() {
                self.pop_front_one();
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_ring_create(
    max_bytes: usize,
    max_packets: usize,
    max_duration_us: i64,
) -> *mut ObsRustRing {
    let p = malloc(core::mem::size_of::<ObsRustRing>()) as *mut ObsRustRing;
    if p.is_null() {
        return ptr::null_mut();
    }
    ptr::write(
        p,
        ObsRustRing {
            arena: ptr::null_mut(),
            arena_cap: 0,
            arena_head: 0,
            arena_tail: 0,
            arena_wrap_end: 0,
            meta: ptr::null_mut(),
            meta_cap: 0,
            meta_head: 0,
            meta_len: 0,
            next_seq: 1,
            gops: ptr::null_mut(),
            gop_cap: 0,
            gop_head: 0,
            gop_len: 0,
            max_bytes: max_bytes.max(1024 * 1024),
            max_packets: max_packets.max(256),
            max_duration_us: max_duration_us.max(1_000_000),
            total_payload_bytes: 0,
            first_video_pts_us: 0,
            last_video_pts_us: 0,
            has_video: false,
        },
    );
    p
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_ring_destroy(ring: *mut ObsRustRing) {
    if ring.is_null() {
        return;
    }
    let r = &mut *ring;
    if !r.arena.is_null() {
        free(r.arena);
    }
    if !r.meta.is_null() {
        free(r.meta as *mut u8);
    }
    if !r.gops.is_null() {
        free(r.gops as *mut u8);
    }
    free(ring as *mut u8);
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_ring_clear(ring: *mut ObsRustRing) {
    if ring.is_null() {
        return;
    }
    let r = &mut *ring;
    r.reset_empty();
    // Release large arena back to Scudo when cleared (stop/idle)
    if !r.arena.is_null() {
        free(r.arena);
        r.arena = ptr::null_mut();
        r.arena_cap = 0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_ring_set_limits(
    ring: *mut ObsRustRing,
    max_bytes: usize,
    max_duration_us: i64,
) {
    if ring.is_null() {
        return;
    }
    let r = &mut *ring;
    r.max_bytes = max_bytes.max(1024 * 1024);
    r.max_duration_us = max_duration_us.max(1_000_000);
    r.prune();
    r.shrink_arena_if_oversized();
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_ring_push(
    ring: *mut ObsRustRing,
    data: *const u8,
    len: usize,
    pts_us: i64,
    dts_us: i64,
    tb_num: i32,
    tb_den: i32,
    track: i32,
    is_audio: bool,
    keyframe: bool,
) -> bool {
    if ring.is_null() || data.is_null() || len == 0 || len > (u32::MAX as usize) {
        return false;
    }
    let r = &mut *ring;
    if len > r.max_bytes {
        return false;
    }

    if !r.ensure_meta_cap(r.meta_len + 1) {
        return false;
    }
    let is_v_kf = !is_audio && keyframe;
    if is_v_kf && !r.ensure_gop_cap(r.gop_len + 1) {
        return false;
    }

    // Reserve contiguous arena space: try direct fit -> grow -> evict oldest GOP/packet
    let off = loop {
        if let Some(o) = r.arena_try_alloc(len) {
            break o;
        }
        if r.grow_arena(len) {
            if let Some(o) = r.arena_try_alloc(len) {
                break o;
            }
        }
        if r.meta_len == 0 {
            return false;
        }
        if !r.evict_oldest_gop() {
            r.pop_front_one();
        }
    };

    ptr::copy_nonoverlapping(data, r.arena.add(off), len);

    let seq = r.next_seq;
    r.next_seq = r.next_seq.wrapping_add(1);
    let mut flags = 0u32;
    if is_audio {
        flags |= FLAG_AUDIO;
    }
    if is_v_kf {
        flags |= FLAG_KEYFRAME;
    }

    let slot = (r.meta_head + r.meta_len) % r.meta_cap;
    ptr::write(
        r.meta.add(slot),
        Meta {
            arena_off: off,
            size: len as u32,
            flags,
            pts_us,
            dts_us,
            tb_num,
            tb_den,
            track,
            seq,
        },
    );
    r.meta_len += 1;
    r.total_payload_bytes += len;

    if !is_audio {
        if !r.has_video {
            r.has_video = true;
            r.first_video_pts_us = pts_us;
        }
        r.last_video_pts_us = pts_us;
        if is_v_kf {
            let gslot = (r.gop_head + r.gop_len) % r.gop_cap;
            ptr::write(r.gops.add(gslot), GopEntry { seq, pts_us });
            r.gop_len += 1;
        }
    }

    r.prune();
    true
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_ring_stats(ring: *const ObsRustRing) -> ObsRustRingStats {
    if ring.is_null() {
        return ObsRustRingStats {
            packet_count: 0,
            total_bytes: 0,
            duration_us: 0,
            latest_video_pts_us: -1,
            gop_count: 0,
        };
    }
    let r = &*ring;
    let dur = if r.has_video && r.last_video_pts_us > r.first_video_pts_us {
        r.last_video_pts_us - r.first_video_pts_us
    } else {
        0
    };
    ObsRustRingStats {
        packet_count: r.meta_len,
        total_bytes: r.total_payload_bytes,
        duration_us: dur,
        latest_video_pts_us: if r.has_video { r.last_video_pts_us } else { -1 },
        gop_count: r.gop_len as u32,
    }
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_ring_snapshot(
    ring: *const ObsRustRing,
    clip_duration_us: i64,
    out: *mut ObsRustSnapshot,
) -> bool {
    if out.is_null() {
        return false;
    }
    ptr::write(
        out,
        ObsRustSnapshot {
            payload: ptr::null_mut(),
            payload_bytes: 0,
            packets: ptr::null_mut(),
            packet_count: 0,
        },
    );
    if ring.is_null() {
        return false;
    }
    let r = &*ring;
    if r.meta_len == 0 || !r.has_video || r.gop_len == 0 {
        return false;
    }

    // Choose starting keyframe via O(log G) / O(G) GOP index (typically 5..60 entries!)
    let mut start_seq = r.gop_at(0).seq;
    if clip_duration_us > 0 {
        let cutoff = r.last_video_pts_us.saturating_sub(clip_duration_us);
        for g in 0..r.gop_len {
            let entry = r.gop_at(g);
            if entry.pts_us <= cutoff {
                start_seq = entry.seq;
            } else {
                break;
            }
        }
    }

    // Binary search start_seq inside meta ring (monotonic seq)
    let mut lo = 0usize;
    let mut hi = r.meta_len;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if r.meta_at(mid).seq < start_seq {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo >= r.meta_len {
        return false;
    }

    let count = r.meta_len - lo;
    let mut total_bytes = 0usize;
    for i in lo..r.meta_len {
        total_bytes += r.meta_at(i).size as usize;
    }
    if total_bytes == 0 {
        return false;
    }

    let payload = malloc(total_bytes);
    if payload.is_null() {
        return false;
    }
    let pkts_bytes = match count.checked_mul(core::mem::size_of::<ObsRustSnapPacket>()) {
        Some(b) => b,
        None => {
            free(payload);
            return false;
        }
    };
    let packets = malloc(pkts_bytes) as *mut ObsRustSnapPacket;
    if packets.is_null() {
        free(payload);
        return false;
    }

    let mut cursor = 0usize;
    for k in 0..count {
        let m = *r.meta_at(lo + k);
        let sz = m.size as usize;
        if sz > 0 {
            ptr::copy_nonoverlapping(r.arena.add(m.arena_off), payload.add(cursor), sz);
        }
        ptr::write(
            packets.add(k),
            ObsRustSnapPacket {
                offset: cursor,
                size: m.size,
                flags: m.flags,
                pts_us: m.pts_us,
                dts_us: m.dts_us,
                tb_num: m.tb_num,
                tb_den: m.tb_den,
                track: m.track,
            },
        );
        cursor += sz;
    }

    ptr::write(
        out,
        ObsRustSnapshot {
            payload,
            payload_bytes: total_bytes,
            packets,
            packet_count: count,
        },
    );
    true
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_snapshot_free(snap: *mut ObsRustSnapshot) {
    if snap.is_null() {
        return;
    }
    let s = &mut *snap;
    if !s.payload.is_null() {
        free(s.payload);
        s.payload = ptr::null_mut();
    }
    if !s.packets.is_null() {
        free(s.packets as *mut u8);
        s.packets = ptr::null_mut();
    }
    s.payload_bytes = 0;
    s.packet_count = 0;
}

#[inline]
fn find_start_code(data: &[u8], from: usize) -> Option<usize> {
    if data.len() < 4 || from >= data.len() {
        return None;
    }
    let mut i = from;
    while i + 3 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 && (data[i + 2] == 1 || (data[i + 2] == 0 && data[i + 3] == 1)) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Safe bounds-checked Annex-B CSD splitter (SPS + PPS for AMediaMuxer csd-0 / csd-1).
#[no_mangle]
pub unsafe extern "C" fn obs_rust_split_annexb_csd(
    csd: *const u8,
    len: usize,
) -> ObsRustAnnexBSplit {
    if csd.is_null() || len == 0 {
        return ObsRustAnnexBSplit { sps_off: 0, sps_len: 0, pps_off: 0, pps_len: 0 };
    }
    if len < 5 {
        return ObsRustAnnexBSplit { sps_off: 0, sps_len: len, pps_off: 0, pps_len: 0 };
    }
    let slice = core::slice::from_raw_parts(csd, len);
    let first = match find_start_code(slice, 0) {
        Some(idx) => idx,
        None => return ObsRustAnnexBSplit { sps_off: 0, sps_len: len, pps_off: 0, pps_len: 0 },
    };
    let sc_len = if slice[first + 2] == 1 { 3 } else { 4 };
    match find_start_code(slice, first + sc_len) {
        Some(second) => ObsRustAnnexBSplit {
            sps_off: first,
            sps_len: second - first,
            pps_off: second,
            pps_len: len - second,
        },
        None => ObsRustAnnexBSplit {
            sps_off: first,
            sps_len: len - first,
            pps_off: 0,
            pps_len: 0,
        },
    }
}
