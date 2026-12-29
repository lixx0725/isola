//! 可确定性驱动的运行时。宿主选择执行器，调度与消息策略不创建线程。
#![forbid(unsafe_code)]
pub mod message;
pub mod notice;
pub mod schedule;

/// 组件定义任务与结果类型。宿主决定执行器、服务注入和取消方式。
pub trait Task<Services>: Send + Sync {
    /// 可跨线程交还所属组件的业务结果，包含业务错误。
    type Output: Send;
    /// 不直接持有视图。完成后由宿主校验派发票据。
    fn run(&self, services: &Services) -> impl Future<Output = Self::Output> + Send;
}
pub mod config;
