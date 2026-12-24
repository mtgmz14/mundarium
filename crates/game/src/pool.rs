//! Worker threads that stay alive between frames.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

type Job = *const (dyn Fn(usize, usize) + Sync);
struct Task { job: Job, count: usize }
unsafe impl Send for Task {}
struct State { round: u64, task: Option<Task>, active: usize, quit: bool }
struct Shared { state: Mutex<State>, wake: Condvar, done: Condvar, next: AtomicUsize }

pub struct Pool { shared: Arc<Shared>, threads: Vec<std::thread::JoinHandle<()>>, busy: Mutex<()> }

impl Pool {
    /// `n` counts the calling thread too.
    pub fn new(n: usize) -> Pool {
        let shared = Arc::new(Shared { state: Mutex::new(State { round: 0, task: None, active: 0, quit: false }), wake: Condvar::new(), done: Condvar::new(), next: AtomicUsize::new(0) });
        let threads = (1..n.max(1)).map(|id| { let s = shared.clone(); std::thread::Builder::new().name(format!("draw {id}")).spawn(move || Self::work(&s, id)).expect("cannot start a thread") }).collect();
        Pool { shared, threads, busy: Mutex::new(()) }
    }
    pub fn size(&self) -> usize { self.threads.len() + 1 }
    fn work(s: &Shared, id: usize) {
        let mut seen = 0;
        let mut g = s.state.lock().unwrap();
        loop {
            while !g.quit && (g.round == seen || g.task.is_none()) { if g.task.is_none() { seen = g.round; } g = s.wake.wait(g).unwrap(); }
            if g.quit { return; }
            seen = g.round;
            let t = g.task.as_ref().unwrap();
            let (job, count) = (t.job, t.count);
            g.active += 1;
            drop(g);
            loop { let i = s.next.fetch_add(1, Ordering::Relaxed); if i >= count { break; } unsafe { (*job)(id, i) }; }
            g = s.state.lock().unwrap();
            g.active -= 1;
            if g.active == 0 { s.done.notify_all(); }
        }
    }
    /// Calls `f(worker, i)` for every `i` below `count` and returns when all calls are over.
    pub fn run(&self, count: usize, f: impl Fn(usize, usize) + Sync) {
        if count == 0 { return; }
        if self.threads.is_empty() || count == 1 { for i in 0..count { f(0, i); } return; }
        let _one = self.busy.lock().unwrap();
        let r: &(dyn Fn(usize, usize) + Sync) = &f;
        // The borrow outlives its use: this function does not return before every worker has let go of it.
        let job: Job = unsafe { std::mem::transmute(r) };
        let s = &*self.shared;
        { let mut g = s.state.lock().unwrap(); s.next.store(0, Ordering::Relaxed); g.task = Some(Task { job, count }); g.round += 1; }
        s.wake.notify_all();
        struct Close<'a>(&'a Shared);
        impl Drop for Close<'_> { fn drop(&mut self) { self.0.next.store(usize::MAX / 2, Ordering::Relaxed); let mut g = self.0.state.lock().unwrap(); g.task = None; while g.active > 0 { g = self.0.done.wait(g).unwrap(); } } }
        let _close = Close(s);
        loop { let i = s.next.fetch_add(1, Ordering::Relaxed); if i >= count { break; } f(0, i); }
        // Work already taken by others must finish before `next` is touched again; `Close` waits for it.
    }
}
impl Drop for Pool { fn drop(&mut self) { self.shared.state.lock().unwrap().quit = true; self.shared.wake.notify_all(); for t in self.threads.drain(..) { let _ = t.join(); } } }

/// Makes room for others: the calling thread gives way to those that draw whenever all cores are busy.
pub fn give_way() {
    #[cfg(target_os = "linux")]
    unsafe {
        // On Linux every thread has a niceness of its own; 0 stands for the calling one.
        unsafe extern "C" { fn setpriority(which: i32, who: u32, prio: i32) -> i32; }
        setpriority(0, 0, 6);
    }
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        unsafe extern "system" { fn GetCurrentThread() -> *mut std::ffi::c_void; fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32; }
        SetThreadPriority(GetCurrentThread(), -1);
    }
}

/// Lets workers write to disjoint parts of one slice.
pub struct Split<T>(*mut T, usize);
unsafe impl<T: Send> Sync for Split<T> {}
unsafe impl<T: Send> Send for Split<T> {}
impl<T> Split<T> {
    pub fn new(s: &mut [T]) -> Split<T> { Split(s.as_mut_ptr(), s.len()) }
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize { self.1 }
    /// # Safety
    /// No two workers may hold the same element at the same time.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn at(&self, i: usize) -> &mut T { assert!(i < self.1); unsafe { &mut *self.0.add(i) } }
    /// # Safety
    /// Ranges handed out at the same time must not overlap.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn range(&self, a: usize, n: usize) -> &mut [T] { assert!(a + n <= self.1); unsafe { std::slice::from_raw_parts_mut(self.0.add(a), n) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_item_once() {
        let p = Pool::new(4);
        for round in 0..2000 {
            let n = round % 97;
            let mut hits = vec![0u8; n];
            let s = Split::new(&mut hits);
            p.run(n, |_, i| unsafe { *s.at(i) += 1 });
            assert!(hits.iter().all(|&h| h == 1));
        }
    }
}
