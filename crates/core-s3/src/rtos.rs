//! Single-primary-executor ownership for esp-rtos 0.4 / Embassy 0.10.
//!
//! Start from CPU0 thread mode, then optionally start a synchronous CPU1 worker,
//! then run the primary executor. Do not combine this layer with direct scheduler
//! startup, another executor, or another Embassy time driver. Claims only detect
//! calls through this layer; upstream state is not publicly queryable.
//!
//! esp-rtos may panic internally (including its second-core scheduler timeout,
//! allocation, and context assertions). These panics cannot be converted to typed
//! errors in this no_std layer. The readiness deadline bounds our wait, not the
//! upstream call or an interrupt-disabled/stalled system. Timeout does not cancel
//! the worker: it can enter later, and its stack must remain permanently owned.
//! No arbitrary affinity, per-task stack, priority, or high-water API is provided.

#![deny(unsafe_code)]

use core::sync::atomic::{AtomicBool, Ordering};

/// Conservative minimum heap capacity in bytes. This is registration policy,
/// not a promise that RTOS/radio/application allocations will fit.
pub const MIN_INTERNAL_HEAP_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeapError {
    EmptyStorage,
    StorageTooSmall,
    StorageAlreadyConsumed,
    GlobalAlreadyInitialized,
    NotInternalRam,
    NotInitialized,
}

/// Host-pure heap capacity validation; alignment is provided by the storage type.
pub const fn validate_internal_heap_size(bytes: usize) -> Result<(), HeapError> {
    if bytes == 0 {
        Err(HeapError::EmptyStorage)
    } else if bytes < MIN_INTERNAL_HEAP_BYTES {
        Err(HeapError::StorageTooSmall)
    } else {
        Ok(())
    }
}

/// Fixed-size, pointer-free snapshot of the entire global heap, in bytes.
/// This includes any regions subsequently registered outside this layer.
/// Optional counters are unavailable (`None`): the current dependency contract
/// does not enable esp-alloc's `internal-heap-stats` feature. No substitute
/// estimates are fabricated, even if downstream feature unification enables it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeapSnapshot {
    pub total: usize,
    pub current: usize,
    pub max: Option<usize>,
    pub free: usize,
    pub allocated: Option<u64>,
    pub freed: Option<u64>,
}

/// Conservative wrapper policy, not a guarantee against worker stack overflow.
pub const MIN_WORKER_STACK_BYTES: usize = 4096;
/// Maximum wrapper readiness wait.
pub const MAX_STARTUP_TIMEOUT_US: u32 = 10_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeConfig {
    pub worker_ready_timeout_us: u32,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            worker_ready_timeout_us: 1_000_000,
        }
    }
}

impl RuntimeConfig {
    pub const fn validate(self) -> Result<(), ConfigError> {
        if self.worker_ready_timeout_us == 0
            || self.worker_ready_timeout_us > MAX_STARTUP_TIMEOUT_US
        {
            Err(ConfigError::InvalidStartupTimeout)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigError {
    InvalidStartupTimeout,
    EmptyStack,
    StackTooSmall,
    StackNotMultipleOf16,
}

/// Validate before constructing an esp-hal `Stack`.
pub const fn validate_worker_stack(bytes: usize) -> Result<(), ConfigError> {
    if bytes == 0 {
        Err(ConfigError::EmptyStack)
    } else if bytes < MIN_WORKER_STACK_BYTES {
        Err(ConfigError::StackTooSmall)
    } else if !bytes.is_multiple_of(16) {
        Err(ConfigError::StackNotMultipleOf16)
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeError {
    InvalidConfig(ConfigError),
    AlreadyStarted,
    WrongCore,
    ExecutorAlreadyConsumed,
    ExecutorStorageOccupied,
    WorkerAlreadyStarted,
    WorkerStackStorageOccupied,
    WorkerReadinessTimeout,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskError {
    AlreadyConsumed,
    Busy,
}

struct Claim(AtomicBool);
impl Claim {
    const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    fn take(&self) -> bool {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

/// One-shot task submission owning its permanent future storage.
/// Declare this in static storage; neither the storage nor its claim is exposed,
/// so downstream code cannot re-wrap it to bypass the one-shot invariant.
/// A failed busy attempt also consumes the task (busy is mapped defensively).
///
/// `F` must be a nameable future type for a conventional static declaration.
/// Anonymous async-function/block futures cannot generally be named on stable
/// Rust. Use a concrete future type, or caller-static `StaticCell` storage with
/// type inference where supported; this API does not erase future types or
/// replace Embassy's task macros.
/// The factory is only called when Embassy can claim the storage. Construction
/// in-place uses Embassy's API; elimination of temporary stack copies depends on
/// compiler optimization, as documented by Embassy.
pub struct StaticTask<F: core::future::Future + 'static> {
    storage: embassy_executor::raw::TaskStorage<F>,
    consumed: Claim,
}

impl<F: core::future::Future + 'static> StaticTask<F> {
    pub const fn new() -> Self {
        Self {
            storage: embassy_executor::raw::TaskStorage::new(),
            consumed: Claim::new(),
        }
    }

    pub fn spawn(
        &'static self,
        spawner: embassy_executor::Spawner,
        factory: impl FnOnce() -> F,
    ) -> Result<(), TaskError> {
        if !self.consumed.take() {
            return Err(TaskError::AlreadyConsumed);
        }
        let token = self.storage.spawn(factory).map_err(|_| TaskError::Busy)?;
        spawner.spawn(token);
        Ok(())
    }
}

impl<F: core::future::Future + 'static> Default for StaticTask<F> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "xtensa")]
mod target {
    use super::*;
    use esp_hal::peripherals::{CPU_CTRL, FROM_CPU_INTR0, FROM_CPU_INTR1};
    use static_cell::StaticCell;

    static HEAP_REGISTERED: Claim = Claim::new();

    #[repr(align(16))]
    struct HeapBytes<const N: usize> {
        bytes: core::mem::MaybeUninit<[u8; N]>,
    }

    /// Caller-static internal heap backing, with capacity `N` bytes (excluding
    /// alignment padding and wrapper metadata). Declare with `static`, in normal
    /// internal `.bss`/`.data` RAM under the CoreS3 linker layout. Do not place it
    /// in PSRAM, a custom external-RAM link section, or recycled boot memory.
    /// The linker must reserve this object exclusively for its entire lifetime.
    /// A conservative ESP32-S3 internal-DRAM range check rejects other placement.
    ///
    /// Initialize before scheduler startup and before any other heap registration.
    /// This boundary permits only one global registration, not additional regions.
    /// Direct upstream registrations must not race initialization; they are outside
    /// this layer's ownership protocol. Failed claims are never released.
    pub struct InternalHeapStorage<const N: usize> {
        cell: static_cell::ConstStaticCell<HeapBytes<N>>,
        consumed: Claim,
        initialized: AtomicBool,
    }

    impl<const N: usize> InternalHeapStorage<N> {
        pub const fn new() -> Self {
            Self {
                cell: static_cell::ConstStaticCell::new(HeapBytes {
                    bytes: core::mem::MaybeUninit::uninit(),
                }),
                consumed: Claim::new(),
                initialized: AtomicBool::new(false),
            }
        }

        /// Register exactly once as Internal with `esp_alloc::HEAP`.
        /// No backing references or pointers are returned to the caller.
        pub fn initialize(&'static self) -> Result<(), HeapError> {
            validate_internal_heap_size(N)?;
            if !self.consumed.take() {
                return Err(HeapError::StorageAlreadyConsumed);
            }
            if !HEAP_REGISTERED.take() {
                return Err(HeapError::GlobalAlreadyInitialized);
            }
            let backing = self
                .cell
                .try_take()
                .ok_or(HeapError::StorageAlreadyConsumed)?;
            let ptr = backing.bytes.as_mut_ptr().cast::<u8>();
            let start = ptr as usize;
            let end = start.checked_add(N).ok_or(HeapError::NotInternalRam)?;
            // Conservative CoreS3 / ESP32-S3 byte-addressable internal DRAM window.
            if start < 0x3fc8_8000 || end > 0x3fd0_0000 {
                return Err(HeapError::NotInternalRam);
            }
            if esp_alloc::HEAP
                .stats()
                .region_stats
                .iter()
                .any(Option::is_some)
            {
                return Err(HeapError::GlobalAlreadyInitialized);
            }
            // SAFETY: The caller-static private ConstStaticCell permanently
            // owns this live allocation and yields its unique mutable backing
            // only once. No references/pointers escape except to the allocator,
            // and none are used here after registration. HeapBytes guarantees
            // 16-byte alignment; N is validated nonzero and conservatively
            // large. Normal internal static placement is a linker assumption,
            // reinforced by the full-range internal-DRAM check above. The
            // linker-reserved object does not overlap other live objects;
            // the empty global heap check excludes existing regions. Local/global
            // atomic claims enforce one-time registration and serialize this BSP
            // boundary. Direct upstream registration is outside this protocol and
            // must not race the check/add sequence, as documented above. Each
            // allocator API manages its own locking; no outer lock is held.
            #[allow(unsafe_code)]
            unsafe {
                esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(
                    ptr,
                    N,
                    esp_alloc::MemoryCapability::Internal.into(),
                ));
            }
            self.initialized.store(true, Ordering::Release);
            Ok(())
        }

        /// Snapshot after successful registration; no allocation, polling, or
        /// unbounded collection. The allocator briefly locks its fixed regions.
        pub fn snapshot(&self) -> Result<HeapSnapshot, HeapError> {
            if !self.initialized.load(Ordering::Acquire) {
                return Err(HeapError::NotInitialized);
            }
            let stats = esp_alloc::HEAP.stats();
            Ok(HeapSnapshot {
                total: stats.size,
                current: stats.current_usage,
                max: None,
                free: stats
                    .region_stats
                    .iter()
                    .flatten()
                    .map(|region| region.free)
                    .sum(),
                allocated: None,
                freed: None,
            })
        }
    }

    impl<const N: usize> Default for InternalHeapStorage<N> {
        fn default() -> Self {
            Self::new()
        }
    }

    static STARTED: Claim = Claim::new();
    static WORKER: Claim = Claim::new();
    static EXECUTOR: Claim = Claim::new();

    /// Permanent storage for the single primary executor. The inner cell is
    /// private and cannot be borrowed, extracted, or wrapped a second time.
    pub struct PrimaryExecutorStorage {
        cell: StaticCell<esp_rtos::embassy::Executor>,
    }

    impl PrimaryExecutorStorage {
        pub const fn new() -> Self {
            Self {
                cell: StaticCell::new(),
            }
        }
    }

    impl Default for PrimaryExecutorStorage {
        fn default() -> Self {
            Self::new()
        }
    }

    /// Permanent CPU1 worker stack and its one-shot entry state.
    /// `N` is the stack capacity in bytes, not words; wrapper metadata adds
    /// overhead to the total object size. Startup validates `N` before creating
    /// the HAL stack. The inner storage cannot be extracted or re-wrapped.
    pub struct Cpu1WorkerStack<const N: usize> {
        cell: StaticCell<esp_hal::system::Stack<N>>,
        consumed: Claim,
        ready: AtomicBool,
    }

    impl<const N: usize> Cpu1WorkerStack<N> {
        pub const fn new() -> Self {
            Self {
                cell: StaticCell::new(),
                consumed: Claim::new(),
                ready: AtomicBool::new(false),
            }
        }

        /// Whether the worker wrapper has entered, even if startup timed out.
        /// This does not indicate application initialization or completion.
        pub fn is_ready(&self) -> bool {
            self.ready.load(Ordering::Acquire)
        }
    }

    impl<const N: usize> Default for Cpu1WorkerStack<N> {
        fn default() -> Self {
            Self::new()
        }
    }

    /// Unique scheduler ownership token; not constructible without startup.
    pub struct CoreS3Runtime {
        config: RuntimeConfig,
    }

    impl CoreS3Runtime {
        /// Validate and claim before calling `esp_rtos::start` on CPU0.
        /// Configure the upstream allocator beforehand when required. Direct
        /// upstream startup cannot be detected. Panic leaves the claim consumed.
        /// The interrupt token is retained for source compatibility; esp-rtos 0.5
        /// manages its scheduler interrupts internally.
        pub fn start(
            config: RuntimeConfig,
            timer: impl esp_rtos::TimerSource,
            _interrupt: FROM_CPU_INTR0<'static>,
        ) -> Result<Self, RuntimeError> {
            Self::start_with_timer(config, timer)
        }

        /// Start CPU0 with esp-rtos-managed interrupts (HAL 1.3 and newer).
        pub fn start_with_timer(
            config: RuntimeConfig,
            timer: impl esp_rtos::TimerSource,
        ) -> Result<Self, RuntimeError> {
            config.validate().map_err(RuntimeError::InvalidConfig)?;
            if esp_hal::system::Cpu::current() != esp_hal::system::Cpu::ProCpu {
                return Err(RuntimeError::WrongCore);
            }
            if !STARTED.take() {
                return Err(RuntimeError::AlreadyStarted);
            }
            esp_rtos::start(timer);
            Ok(Self { config })
        }

        /// Claim caller-static storage and run the only primary executor forever.
        /// No executor reference is exposed and no additional time driver is made.
        pub fn run(
            self,
            storage: &'static PrimaryExecutorStorage,
            init: impl FnOnce(embassy_executor::Spawner),
        ) -> Result<core::convert::Infallible, RuntimeError> {
            if esp_hal::system::Cpu::current() != esp_hal::system::Cpu::ProCpu {
                return Err(RuntimeError::WrongCore);
            }
            if !EXECUTOR.take() {
                return Err(RuntimeError::ExecutorAlreadyConsumed);
            }
            let executor = storage
                .cell
                .try_init_with(esp_rtos::embassy::Executor::new)
                .ok_or(RuntimeError::ExecutorStorageOccupied)?;
            executor.run(init)
        }

        /// Start a synchronous CPU1 worker, not an executor. Readiness means the
        /// wrapper entered, not that application initialization has completed.
        /// Errors after claiming do not release ownership or permit retries.
        /// Upstream can panic internally; see module-level timeout limitations.
        /// The interrupt token is retained for source compatibility with 0.5.x;
        /// esp-rtos 0.5 manages its scheduler interrupts internally.
        pub fn start_worker<const N: usize>(
            &self,
            cpu: CPU_CTRL<'static>,
            _interrupt: FROM_CPU_INTR1<'static>,
            storage: &'static Cpu1WorkerStack<N>,
            worker: impl FnOnce() + Send + 'static,
        ) -> Result<(), RuntimeError> {
            self.start_worker_with_stack(cpu, storage, worker)
        }

        /// Start CPU1 with esp-rtos-managed interrupts (HAL 1.3 and newer).
        /// Readiness, stack ownership, and timeout semantics match `start_worker`.
        pub fn start_worker_with_stack<const N: usize>(
            &self,
            cpu: CPU_CTRL<'static>,
            storage: &'static Cpu1WorkerStack<N>,
            worker: impl FnOnce() + Send + 'static,
        ) -> Result<(), RuntimeError> {
            validate_worker_stack(N).map_err(RuntimeError::InvalidConfig)?;
            if esp_hal::system::Cpu::current() != esp_hal::system::Cpu::ProCpu {
                return Err(RuntimeError::WrongCore);
            }
            if !WORKER.take() {
                return Err(RuntimeError::WorkerAlreadyStarted);
            }
            if !storage.consumed.take() {
                return Err(RuntimeError::WorkerAlreadyStarted);
            }
            let stack = storage
                .cell
                .try_init_with(esp_hal::system::Stack::new)
                .ok_or(RuntimeError::WorkerStackStorageOccupied)?;
            let start = esp_hal::time::Instant::now();
            esp_rtos::start_second_core(cpu, stack, move || {
                storage.ready.store(true, Ordering::Release);
                worker();
            });
            while !storage.is_ready() {
                if start.elapsed().as_micros() >= u64::from(self.config.worker_ready_timeout_us) {
                    return Err(RuntimeError::WorkerReadinessTimeout);
                }
                esp_hal::rom::ets_delay_us(1);
            }
            Ok(())
        }
    }
}

#[cfg(target_arch = "xtensa")]
pub use target::{CoreS3Runtime, Cpu1WorkerStack, InternalHeapStorage, PrimaryExecutorStorage};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heap_size_validation() {
        assert_eq!(validate_internal_heap_size(0), Err(HeapError::EmptyStorage));
        assert_eq!(
            validate_internal_heap_size(1),
            Err(HeapError::StorageTooSmall)
        );
        assert_eq!(
            validate_internal_heap_size(MIN_INTERNAL_HEAP_BYTES - 1),
            Err(HeapError::StorageTooSmall)
        );
        assert_eq!(validate_internal_heap_size(MIN_INTERNAL_HEAP_BYTES), Ok(()));
        assert_eq!(
            validate_internal_heap_size(MIN_INTERNAL_HEAP_BYTES + 1),
            Ok(())
        );
    }

    #[test]
    fn stack_validation() {
        assert_eq!(validate_worker_stack(0), Err(ConfigError::EmptyStack));
        assert_eq!(validate_worker_stack(16), Err(ConfigError::StackTooSmall));
        assert_eq!(
            validate_worker_stack(4097),
            Err(ConfigError::StackNotMultipleOf16)
        );
        assert_eq!(validate_worker_stack(4096), Ok(()));
        assert_eq!(validate_worker_stack(8192), Ok(()));
    }

    #[test]
    fn timeout_validation() {
        for timeout in [0, MAX_STARTUP_TIMEOUT_US + 1] {
            assert_eq!(
                RuntimeConfig {
                    worker_ready_timeout_us: timeout
                }
                .validate(),
                Err(ConfigError::InvalidStartupTimeout)
            );
        }
        assert_eq!(RuntimeConfig::default().validate(), Ok(()));
        assert_eq!(
            RuntimeConfig {
                worker_ready_timeout_us: MAX_STARTUP_TIMEOUT_US
            }
            .validate(),
            Ok(())
        );
    }

    #[test]
    fn task_owns_its_one_shot_claim() {
        static TASK: StaticTask<core::future::Ready<()>> = StaticTask::new();
        assert!(TASK.consumed.take());
        assert!(!TASK.consumed.take());
        let other = StaticTask::<core::future::Ready<()>>::default();
        assert!(other.consumed.take());
    }

    #[test]
    fn claims_are_permanent() {
        let claim = Claim::new();
        assert!(claim.take());
        assert!(!claim.take());
        assert!(!claim.take());
    }
}
