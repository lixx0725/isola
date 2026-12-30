//! 仅内存的入站消息通道。微信、邮箱等来源按账号隔离，天气和闹钟不进入此列表。
//! 预留设计：右侧入口读取待处理摘要，分离卡片有独立时效。验证码回调须核对消息身份与更新代次。
use std::time::Instant;
/// 标识不携带发送者名称和正文。
#[derive(PartialEq, Eq, Clone, Copy)]
pub struct MessageId {
    /// 来源类型。
    pub source: &'static str,
    /// 会话内账号编号。
    pub account: u64,
    /// 来源分配的消息标识。
    pub local: u64,
}
/// 设计约定：不派生 Debug 或 Serialize，避免将敏感内容写入日志或文件。
pub struct Message {
    /// 按身份更新或撤回。
    pub id: MessageId,
    /// 本机摘要，展示前必须经过隐私裁决。
    pub summary: String,
    /// 临时保存上限。
    pub expires: Instant,
}
/// 与通知队列分别管理，收起卡片不会清空摘要。
#[derive(Default)]
pub struct Inbox(Vec<Message>);
impl Inbox {
    /// 返回是否为新消息，重复更新不产生额外提醒。
    pub fn receive(&mut self, message: Message, now: Instant) -> bool {
        self.0.retain(|m| m.expires > now);
        if message.expires <= now {
            return false;
        }
        let fresh = !self.revoke(message.id);
        self.0.push(message);
        if self.0.len() > 64 {
            self.0.remove(0);
        }
        fresh
    }
    /// 来源主动撤回。
    pub fn revoke(&mut self, id: MessageId) -> bool {
        let len = self.0.len();
        self.0.retain(|m| m.id != id);
        len != self.0.len()
    }
    /// 获取已脱敏的可展示文本，过期项同时释放。
    pub fn summaries(&mut self, now: Instant, private: bool) -> impl Iterator<Item = &str> {
        self.0.retain(|m| m.expires > now);
        self.0.iter().rev().map(move |m| {
            if private {
                "新消息"
            } else {
                m.summary.as_str()
            }
        })
    }
}
#[test]
fn isolation() {
    let now = Instant::now();
    let mut inbox = Inbox::default();
    let message = |account| Message {
        id: MessageId {
            account,
            source: "mail",
            local: 1,
        },
        summary: "sample".into(),
        expires: now + std::time::Duration::from_secs(1),
    };
    assert!(inbox.receive(message(1), now));
    assert!(!inbox.receive(message(1), now));
    assert!(inbox.receive(message(2), now));
    assert!(inbox.revoke(message(1).id));
    assert_eq!(inbox.summaries(now, true).collect::<Vec<_>>(), ["新消息"]);
    assert_eq!(
        inbox
            .summaries(now + std::time::Duration::from_secs(1), false)
            .count(),
        0
    );
}
