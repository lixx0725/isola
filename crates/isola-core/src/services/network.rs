//! 网络服务契约。宿主在首个真实网络组件接入时提供共享传输实现。
//! 设计约定：认证由外部适配器按请求注入，禁止在公共描述和日志里存储令牌。
use std::time::Duration;

/// 必须由具体适配器限制允许访问的目标和跨站重定向。
pub struct Request<'a> {
    /// 完整目标，发送前由传输实现校验。
    pub url: &'a str,
    /// 业务请求体。
    pub method: Method<'a>,
    /// 真实单调时间超时，不受模拟时钟影响。
    pub timeout: Duration,
}
/// 首批只预留只读查询和 JSON 提交。
pub enum Method<'a> {
    /// 读取资源。
    Get,
    /// 已编码的 JSON 请求。
    PostJson(&'a [u8]),
}
/// 实现方应限制响应体大小，业务方解析具体模型。
pub struct Response {
    /// HTTP 状态码。
    pub status: u16,
    /// 完整有界响应体。
    pub body: Vec<u8>,
}
/// 静态分发，方便注入录制样例，不为每次调用装箱。
pub trait Http: Send + Sync {
    /// 传输层错误，显示前须脱敏。
    type Error;
    /// 取消请求时释放对应资源。
    fn send(
        &self,
        request: Request<'_>,
    ) -> impl Future<Output = Result<Response, Self::Error>> + Send;
}
/// 共享 HTTP 传输的 GraphQL 扩展点。查询类型由使用方定义。
pub trait GraphQl<Query>: Http {
    /// 调用方必须处理部分数据与业务 errors 共存的情况。
    type Reply;
    /// 宿主实现应复用同一连接池。
    fn query(&self, query: Query) -> impl Future<Output = Result<Self::Reply, Self::Error>> + Send;
}
