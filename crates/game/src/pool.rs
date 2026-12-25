//! Worker threads that stay alive between frames.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

type Job = *const (dyn Fn(usize, usize) + Sync);
struct Task { job: Job, count: usize }
unsafe impl Send for Task {}
/// `few`: only workers with a number up to this one take part, the others sleep on `doze`.
struct State { round: u64, task: Option<Task>, active: usize, few: usize, quit: bool, /** A worker broke down over its work. */ broken: bool }
struct Shared { state: Mutex<State>, wake: Condvar, doze: Condvar, done: Condvar, next: AtomicUsize }

pub struct Pool { shared: Arc<Shared>, threads: Vec<std::thread::JoinHandle<()>>, busy: Mutex<()> }

impl Pool {
    /// `n` counts the calling thread too.
    pub fn new(n: usize) -> Pool {
        let shared = Arc::new(Shared { state: Mutex::new(State { round: 0, task: None, active: 0, few: usize::MAX, quit: false, broken: false }), wake: Condvar::new(), doze: Condvar::new(), done: Condvar::new(), next: AtomicUsize::new(0) });
        let threads = (1..n.max(1)).map(|id| { let s = shared.clone(); std::thread::Builder::new().name(format!("draw {id}")).spawn(move || Self::work(&s, id)).expect("cannot start a thread") }).collect();
        Pool { shared, threads, busy: Mutex::new(()) }
    }
    pub fn size(&self) -> usize { self.threads.len() + 1 }
    /// How many threads take part at the moment, the calling one included.
    pub fn hands(&self) -> usize { self.size().min(self.shared.state.lock().unwrap().few.saturating_add(1)) }
    /// Lets only `n` threads take part from now on, the calling one included. Fewer threads need less processor time for the
    /// same work where two of them share a core.
    pub fn only(&self, n: usize) {
        let few = n.max(1) - 1;
        let mut g = self.shared.state.lock().unwrap();
        if g.few == few { return; }
        g.few = few;
        drop(g);
        self.shared.wake.notify_all(); self.shared.doze.notify_all();
    }
    fn work(s: &Shared, id: usize) {
        let mut seen = 0;
        let mut g = s.state.lock().unwrap();
        loop {
            while !g.quit && (g.round == seen || g.task.is_none() || id > g.few) { if g.task.is_none() || id > g.few { seen = g.round; } g = if id > g.few { s.doze.wait(g).unwrap() } else { s.wake.wait(g).unwrap() }; }
            if g.quit { return; }
            seen = g.round;
            let t = g.task.as_ref().unwrap();
            let (job, count) = (t.job, t.count);
            g.active += 1;
            drop(g);
            // A fault in one worker must reach the caller, which would otherwise wait for it for ever.
            let fine = catch_unwind(AssertUnwindSafe(|| loop { let i = s.next.fetch_add(1, Ordering::Relaxed); if i >= count { break; } unsafe { (*job)(id, i) }; })).is_ok();
            g = s.state.lock().unwrap();
            g.active -= 1;
            g.broken |= !fine;
            if g.active == 0 { s.done.notify_all(); }
        }
    }
    /// Calls `f(worker, i)` for every `i` below `count` and returns when all calls are over.
    pub fn run(&self, count: usize, f: impl Fn(usize, usize) + Sync) {
        if count == 0 { return; }
        if self.threads.is_empty() || count == 1 { for i in 0..count { f(0, i); } return; }
        let _one = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        let r: &(dyn Fn(usize, usize) + Sync) = &f;
        // The borrow outlives its use: this function does not return before every worker has let go of it.
        let job: Job = unsafe { std::mem::transmute(r) };
        let s = &*self.shared;
        { let mut g = s.state.lock().unwrap(); s.next.store(0, Ordering::Relaxed); g.task = Some(Task { job, count }); g.round += 1; }
        s.wake.notify_all();
        struct Close<'a>(&'a Shared);
        impl Drop for Close<'_> { fn drop(&mut self) { self.0.next.store(usize::MAX / 2, Ordering::Relaxed); let mut g = self.0.state.lock().unwrap(); g.task = None; while g.active > 0 { g = self.0.done.wait(g).unwrap(); } } }
        let close = Close(s);
        loop { let i = s.next.fetch_add(1, Ordering::Relaxed); if i >= count { break; } f(0, i); }
        // Work already taken by others must finish before `next` is touched again; `Close` waits for it.
        drop(close);
        let broken = std::mem::take(&mut s.state.lock().unwrap().broken);
        assert!(!broken, "a worker broke down");
    }
}
impl Drop for Pool { fn drop(&mut self) { self.shared.state.lock().unwrap().quit = true; self.shared.wake.notify_all(); self.shared.doze.notify_all(); for t in self.threads.drain(..) { let _ = t.join(); } } }

/// Makes room for others: the calling thread gives way to those that draw whenever all cores are busy. Only where that means
/// a smaller share. Windows would give such a thread nothing at all for seconds while another program keeps all cores busy.
pub fn give_way() {
    #[cfg(target_os = "linux")]
    unsafe {
        // On Linux every thread has a niceness of its own; 0 stands for the calling one.
        unsafe extern "C" { fn setpriority(which: i32, who: u32, prio: i32) -> i32; }
        setpriority(0, 0, 6);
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
    /// Whoever breaks down over some work, the caller hears of it, and the next work is done as usual.
    #[test]
    fn a_fault_reaches_the_caller() {
        let p = Pool::new(3);
        for round in 0..40 {
            let bad = round % 50;
            let r = catch_unwind(AssertUnwindSafe(|| p.run(50, |_, i| { std::thread::sleep(std::time::Duration::from_micros(50)); assert!(i != bad, "on purpose"); })));
            assert!(r.is_err(), "nobody noticed that {bad} went wrong");
            let mut hits = vec![0u8; 50];
            let s = Split::new(&mut hits);
            p.run(50, |_, i| unsafe { *s.at(i) += 1 });
            assert!(hits.iter().all(|&h| h == 1));
        }
    }
    #[test]
    fn some_may_rest() {
        let p = Pool::new(4);
        for round in 0..600 {
            let n = [1, 2, 4, 3][round / 7 % 4];
            p.only(n);
            assert_eq!(p.hands(), n);
            let mut hits = vec![0u8; 50];
            let s = Split::new(&mut hits);
            p.run(50, |who, i| { assert!(who < n); unsafe { *s.at(i) += 1 } });
            assert!(hits.iter().all(|&h| h == 1));
        }
    }
}
