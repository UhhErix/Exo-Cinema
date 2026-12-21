use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

const RPC_WORKERS: usize = 6;

type Task = Box<dyn FnOnce() + Send + 'static>;

struct Pool {
    queue: Mutex<VecDeque<Task>>,
    cond: Condvar,
}

impl Pool {
    fn new() -> Arc<Self> {
        let pool = Arc::new(Self {
            queue: Mutex::new(VecDeque::new()),
            cond: Condvar::new(),
        });
        for index in 0..RPC_WORKERS {
            let worker = Arc::clone(&pool);
            let _ = std::thread::Builder::new()
                .name(format!("cinema-rpc-worker-{index}"))
                .spawn(move || worker.run());
        }
        pool
    }

    fn run(&self) {
        loop {
            let task = {
                let Ok(mut q) = self.queue.lock() else {
                    return;
                };
                loop {
                    if let Some(t) = q.pop_front() {
                        break t;
                    }
                    let Ok(guard) = self.cond.wait(q) else {
                        return;
                    };
                    q = guard;
                }
            };
            task();
        }
    }

    fn spawn(&self, task: Task) -> bool {
        let Ok(mut q) = self.queue.lock() else {
            return false;
        };
        q.push_back(task);
        self.cond.notify_one();
        true
    }
}

static RPC_POOL: OnceLock<Arc<Pool>> = OnceLock::new();

pub(crate) fn spawn(task: impl FnOnce() + Send + 'static) -> bool {
    RPC_POOL.get_or_init(Pool::new).spawn(Box::new(task))
}
