//! 「连接 = 一条字节流」的统一传输抽象（工作包 W · T-23 · Step 1a）
//!
//! **为什么需要它**：修复前"选哪种传输"隐含在"调哪个函数"里
//!（明文一个入口、TLS 另一个入口）—— 编译器管不着，于是 TLS 完整实现了却
//! 从未被接线（根因：缺「连接＝字节流」这一抽象）。引入本枚举后，**新增一种传输
//! ＝新增一个变体 ⇒ 每个 `match` 都被编译器强制更新**，把"人工清单"变成"编译期约束"。
//!
//! 设计依据：`docs/design/T-23-传输抽象收口方案.md` §3。三个关键取舍：
//! - TLS 变体用 **crate 根的统一枚举** `tokio_rustls::TlsStream<TcpStream>`
//!   （`Client`/`Server` 两个变体都在里面）⇒ 客户端与服务端**共用同一个类型**；
//!   上游文档写的 `tokio_rustls::server::TlsStream<TcpStream>` 在客户端侧用不了。
//! - `Box<…>` 使该变体**无条件 `Unpin`**（`impl<T: ?Sized> Unpin for Box<T>`），
//!   从而使本类型的 `AsyncRead/AsyncWrite` 转发可以全部是**安全代码**。
//! - `#[cfg(feature = "tls")]` 与 `tls.rs` / `network.rs` 的既有 gate 一致
//!   ⇒ `--no-default-features` 仍可编译，且**穷尽性在每个 feature 组合下都成立**。

use std::net::SocketAddr;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;

/// 传输类别（日志 / 统计 / 策略分支）。
///
/// 存在的理由＝**单一来源**：若不提供它，每个需要按传输形态分支的地方都要自己
/// `match` 一次枚举 —— 那又会退化成"多处记得写"（本项目明确要避免的模式）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 传输类别 {
    /// 明文 TCP。**只允许回环链路**（J-5 由 `network::绑定明文服务器` 的绑定语义强制）。
    明文,
    /// TLS。**非回环链路的唯一合法形态**。
    Tls,
    /// 内嵌：`tokio::io::duplex()` 的内存双工流（MC 式单机：无端口、无防火墙、无需 TLS）。
    内嵌,
}

/// 一条连接（三种来源共用同一份帧协议与业务处理）
///
/// 本类型直接实现 `AsyncRead + AsyncWrite`，而 `network::{发送消息, 接收消息, 发送心跳}`
/// 的 bound 只是 `AsyncWriteExt/AsyncReadExt`（由 tokio 的 blanket impl 提供）
/// ⇒ **帧协议与全部业务代码零改动**，只需把流类型换成本类型。
pub enum 传输流 {
    /// 明文 TCP（服务端由 `network::接受传输` 产生；客户端见 Step 1b）
    明文(TcpStream),
    /// TLS（`Box` ⇒ 该变体无条件 `Unpin`；统一枚举 ⇒ 客户端/服务端共用）
    #[cfg(feature = "tls")]
    Tls(Box<tokio_rustls::TlsStream<TcpStream>>),
    /// 内嵌（内存双工流）
    内嵌(tokio::io::DuplexStream),
}

impl 传输流 {
    /// 对端地址。
    ///
    /// - 明文：`TcpStream::peer_addr()`
    /// - TLS：经 `tokio_rustls::TlsStream::get_ref()` 取回**内层** `TcpStream` 再 `peer_addr()`
    ///   （`get_ref() -> (&T, &CommonState)`，见 tokio-rustls 0.26.4 `src/lib.rs:81-93`）
    /// - 内嵌：`None`
    ///
    /// ⚠️ **`None` 有两种含义**：内嵌（**正常**语义，等价本机回环）与查询失败。
    /// 因此策略层必须**配合 [`Self::类别`] 使用**，不得把 `None` 一律当作"本机"：
    /// 明文/TLS 上拿到 `None` 应视为"远端未知"⇒**fail-closed**（拒绝），而不是放行。
    /// **判定只允许一处**：[`判定策略`]（纯函数、无 IO）；本方法只提供它的输入。
    pub fn 对端地址(&self) -> Option<SocketAddr> {
        match self {
            传输流::明文(流) => 流.peer_addr().ok(),
            #[cfg(feature = "tls")]
            传输流::Tls(流) => 流.get_ref().0.peer_addr().ok(),
            传输流::内嵌(_) => None,
        }
    }

    /// 链路是否已加密（供"口令/令牌类帧不得走非加密远端链路"的策略使用）
    pub fn 是否加密(&self) -> bool {
        match self {
            #[cfg(feature = "tls")]
            传输流::Tls(_) => true,
            _ => false,
        }
    }

    /// 传输类别
    pub fn 类别(&self) -> 传输类别 {
        match self {
            传输流::明文(_) => 传输类别::明文,
            #[cfg(feature = "tls")]
            传输流::Tls(_) => 传输类别::Tls,
            传输流::内嵌(_) => 传输类别::内嵌,
        }
    }

    /// 本连接的加密策略判定 —— 走全局**唯一判断点** [`判定策略`]。
    ///
    /// 调用方**不得**自己写 `if 类别 == 明文 && !回环 { 拒绝 }`：那是"多处记得写"，
    /// 正是本仓库最贵的一次返工（TLS 完整实现却从未接线）的根因模式。
    pub fn 判定策略(&self) -> Result<(), 传输策略错误> {
        判定策略(self.类别(), self.对端地址())
    }
}

// ════════════════════════════════════════════════════════════════════════════
// 加密策略（Step 6「加密下沉」）：**唯一判断点**，纯函数、无 IO
// ════════════════════════════════════════════════════════════════════════════
//
// 依据 `docs/design/证书分发方案.md` §7.1（判定表）与 §7.2（三道防线不得互相取代）。
//
// ⚠️ 三道防线**各管一段、不得互相取代**：
//   ① **绑定级**（`network::绑定明文服务器` 恒绑 `127.0.0.1`）—— 结构性：非回环流量在
//      OS 绑定层就到不了明文监听；但它**管不到客户端连接方向**，也管不到未来新增的监听。
//   ② **策略级**（本函数）—— 覆盖客户端方向与任何新增监听，并把"拒绝"变成**可断言的错误码**。
//   ③ **信任级**（证书分发方案主体）—— 让"非回环＝TLS"真的可用（否则用户只能盲信）。
// 因此**不得**因为①已挡住就省掉②，也**不得**因为②会拒绝就把①改回任意地址。

/// 拒绝码：**非回环链路上的明文**（J-5 = ①）。
pub const 码_明文远端: &str = "E_TRANSPORT_PLAINTEXT_REMOTE";
/// 拒绝码：**明文链路上对端地址未知** —— fail-closed（`None` 不得当作"本机"）。
pub const 码_对端未知: &str = "E_TRANSPORT_PEER_UNKNOWN";

/// 加密策略的拒绝理由（结构化 ⇒ 码**逐字稳定**，日志与断言共用同一标识）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 传输策略错误 {
    /// 明文 + 非回环对端
    明文远端,
    /// 明文 + 对端地址未知
    对端未知,
}

impl 传输策略错误 {
    /// 稳定错误码（**唯一来源**：日志与测试断言都取这里，不得各写一份字面量）
    pub fn 错误码(&self) -> &'static str {
        match self {
            Self::明文远端 => 码_明文远端,
            Self::对端未知 => 码_对端未知,
        }
    }
}

impl std::fmt::Display for 传输策略错误 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let 说明 = match self {
            Self::明文远端 => "明文链路只允许回环；非回环一律强制 TLS",
            Self::对端未知 => "明文链路的对端地址未知 ⇒ fail-closed（不得当作本机）",
        };
        write!(f, "{}: {}", self.错误码(), 说明)
    }
}

impl std::error::Error for 传输策略错误 {}

/// 判定表（`docs/design/证书分发方案.md` §7.1 的机器实现）—— **唯一判断点**，无 IO。
///
/// | `类别` | `对端` | 判定 |
/// |---|---|---|
/// | `内嵌` | 任意（恒 `None`） | **允许**（等价本机；内存管道无链路暴露面） |
/// | `明文` | `Some(回环)` | **允许** |
/// | `明文` | `Some(非回环)` | **拒绝** `E_TRANSPORT_PLAINTEXT_REMOTE` |
/// | `明文` | `None` | **拒绝** `E_TRANSPORT_PEER_UNKNOWN` |
/// | `Tls` | 任意（含 `None`） | **允许**（链路可承载；凭据类消息另由信任级校验） |
pub fn 判定策略(类别: 传输类别, 对端: Option<SocketAddr>) -> Result<(), 传输策略错误> {
    match (类别, 对端) {
        (传输类别::Tls, _) => Ok(()),
        (传输类别::内嵌, _) => Ok(()),
        (传输类别::明文, Some(地址)) if 地址.ip().is_loopback() => Ok(()),
        (传输类别::明文, Some(_)) => Err(传输策略错误::明文远端),
        (传输类别::明文, None) => Err(传输策略错误::对端未知),
    }
}

// ════════════════════════════════════════════════════════════════════════════
// AsyncRead / AsyncWrite 转发
// ════════════════════════════════════════════════════════════════════════════
//
// 安全性说明：三个变体的内部类型都是 `Unpin`
//（`TcpStream` ✔；`Box<_>` **恒** `Unpin` ✔；`DuplexStream` ✔；
//  且 rustls 0.23.37 / tokio-rustls 0.26.4 全库无 `PhantomPinned`，故
//  `tokio_rustls::TlsStream<TcpStream>` 亦是自动 `Unpin`）
// ⇒ 本类型自身 `Unpin`，可直接 `get_mut()`；以下转发**全部是安全代码**，无 `unsafe`。

impl AsyncRead for 传输流 {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        缓冲: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            传输流::明文(流) => Pin::new(流).poll_read(cx, 缓冲),
            #[cfg(feature = "tls")]
            传输流::Tls(流) => Pin::new(&mut **流).poll_read(cx, 缓冲),
            传输流::内嵌(流) => Pin::new(流).poll_read(cx, 缓冲),
        }
    }
}

impl AsyncWrite for 传输流 {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        缓冲: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        match self.get_mut() {
            传输流::明文(流) => Pin::new(流).poll_write(cx, 缓冲),
            #[cfg(feature = "tls")]
            传输流::Tls(流) => Pin::new(&mut **流).poll_write(cx, 缓冲),
            传输流::内嵌(流) => Pin::new(流).poll_write(cx, 缓冲),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            传输流::明文(流) => Pin::new(流).poll_flush(cx),
            #[cfg(feature = "tls")]
            传输流::Tls(流) => Pin::new(&mut **流).poll_flush(cx),
            传输流::内嵌(流) => Pin::new(流).poll_flush(cx),
        }
    }

    /// `shutdown` **必须**转发：心跳超时清理靠它主动关流
    ///（`core.rs` 的 P0 修复 —— 只从池中移除而不关流，会让客户端继续写入、
    ///  请求-响应变成"单向黑洞"）。TLS 下即发送 `close_notify`。
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            传输流::明文(流) => Pin::new(流).poll_shutdown(cx),
            #[cfg(feature = "tls")]
            传输流::Tls(流) => Pin::new(&mut **流).poll_shutdown(cx),
            传输流::内嵌(流) => Pin::new(流).poll_shutdown(cx),
        }
    }
}

// ════════════════════════════════════════════════════════════════════════════
// 单元测试
// ════════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{network, 消息类型};

    /// 内嵌流的 accessor 语义：无对端地址（**正常**语义，等价本机）、非加密、类别＝内嵌
    #[tokio::test]
    async fn 内嵌流accessor语义正确() {
        let (客户端, _服务端) = tokio::io::duplex(64);
        let 流 = 传输流::内嵌(客户端);

        assert_eq!(流.类别(), 传输类别::内嵌);
        assert!(!流.是否加密(), "内嵌流是内存管道，不是加密链路");
        assert!(
            流.对端地址().is_none(),
            "内存双工流没有对端地址（策略层需配合 类别() 判定，见 对端地址 的文档）"
        );
    }

    /// 帧协议在 `传输流` 上透明可用：`发送消息`/`接收消息` 逐字往返，
    /// 且 `shutdown` 转发后对端读到 EOF（Ok(None)）而不是错误。
    #[tokio::test]
    async fn 帧协议在传输流上透明可用且shutdown转发() {
        use tokio::io::AsyncWriteExt;

        let (客户端侧, 服务端侧) = tokio::io::duplex(64 * 1024);
        let mut 客户端 = 传输流::内嵌(客户端侧);
        let mut 服务端 = 传输流::内嵌(服务端侧);

        network::发送消息(&mut 客户端, 消息类型::心跳(12345))
            .await
            .expect("在 传输流 上发送应成功（帧协议层零改动）");

        let 收到 = tokio::time::timeout(std::time::Duration::from_secs(10), network::接收消息(&mut 服务端))
            .await
            .expect("接收不应超时")
            .expect("接收不应失败")
            .expect("应收到一条消息");
        match 收到 {
            消息类型::心跳(时间戳) => assert_eq!(时间戳, 12345),
            其它 => panic!("期望 心跳，实际 {:?}", 其它),
        }

        // shutdown 转发（TLS 下即 close_notify；内嵌即关闭写半边）
        客户端.shutdown().await.expect("shutdown 应成功");
        let 结束 = tokio::time::timeout(std::time::Duration::from_secs(10), network::接收消息(&mut 服务端))
            .await
            .expect("EOF 不应超时")
            .expect("EOF 不应算错误");
        assert!(结束.is_none(), "对端 shutdown 之后应读到 EOF（Ok(None)）");
    }

    // ════════════════════════════════════════════════════════════════════════
    // 证书分发方案 §8 的 AC-3 / AC-4（Step 6 加密下沉）
    // ════════════════════════════════════════════════════════════════════════

    /// ★ **AC-3（策略级，负向，表驱动）**：判定表**逐格**覆盖（§7.1 全 5 行），
    /// 且本函数**无 IO** —— 非回环地址用 TEST-NET-1（`192.0.2.0/24`，仅供文档/测试），
    /// **不依赖本机真的有一块非回环网卡**。
    #[test]
    fn ac3_判定表逐格() {
        let 回环_v4: SocketAddr = "127.0.0.1:9060".parse().expect("测试地址应合法");
        let 回环_v6: SocketAddr = "[::1]:9060".parse().expect("测试地址应合法");
        let 非回环_v4: SocketAddr = "192.0.2.7:9060".parse().expect("测试地址应合法");
        // `0.0.0.0` 是"通配地址"，按 `is_loopback()` **不是**回环 —— 必须与真非回环同等拒绝。
        let 通配: SocketAddr = "0.0.0.0:9060".parse().expect("测试地址应合法");

        // 第 1 行：内嵌 ⇒ 允许（等价本机）
        assert_eq!(判定策略(传输类别::内嵌, None), Ok(()), "内嵌＝等价本机 ⇒ 允许");
        // 第 2 行：明文 + 回环 ⇒ 允许（开发/混合模式默认路径）
        assert_eq!(判定策略(传输类别::明文, Some(回环_v4)), Ok(()), "明文+回环 ⇒ 允许");
        assert_eq!(判定策略(传输类别::明文, Some(回环_v6)), Ok(()), "明文+IPv6 回环 ⇒ 允许");
        // 第 3 行：明文 + 非回环 ⇒ 拒绝（J-5 = ①）
        assert_eq!(
            判定策略(传输类别::明文, Some(非回环_v4)),
            Err(传输策略错误::明文远端),
            "非回环明文必须被拒"
        );
        assert_eq!(
            判定策略(传输类别::明文, Some(通配)),
            Err(传输策略错误::明文远端),
            "0.0.0.0 不是回环，必须与真非回环同等拒绝"
        );
        // 第 4 行：明文 + None ⇒ 拒绝（fail-closed；这是本表**唯一**要求 fail-closed 的一格）
        assert_eq!(
            判定策略(传输类别::明文, None),
            Err(传输策略错误::对端未知),
            "None 不得被当作本机"
        );
        // 第 5 行：TLS ⇒ 允许（含 None）
        assert_eq!(判定策略(传输类别::Tls, None), Ok(()), "TLS 链路本身可承载");
        assert_eq!(判定策略(传输类别::Tls, Some(非回环_v4)), Ok(()), "TLS 非回环 ⇒ 允许");
    }

    /// ★ **AC-4（拒绝信号可断言）**：错误码**逐字稳定**，且出现在 `Display` 文案里
    ///（日志与断言共用 `错误码()` 这一处来源）。
    ///
    /// **覆盖范围（P-18；`t103` 更新）**：本测试覆盖判据的**前半句**（"`err.to_string()` 含固定标识"）。
    /// 后半句"**日志**中出现同一标识"：`判定策略` 是纯函数、**按设计不写日志** —— 写日志的责任在
    /// **生产调用点** = `src/server/core.rs::验证登录` 的策略级门禁分支（三个凭据分支各自的
    /// `warn!(…, 拒绝.错误码())`）。该日志行**已由** `src/server/core.rs` 的测试
    /// `f2_非回环明文登录被策略级门禁拒绝且日志带错误码` **真捕获并断言**（测试内装了一个极小的
    /// `log::Log` 捕获器）。⇒ 本测试**只声称**它自己覆盖的那半句。
    #[test]
    fn ac4_拒绝码逐字稳定且出现在文案里() {
        assert_eq!(码_明文远端, "E_TRANSPORT_PLAINTEXT_REMOTE");
        assert_eq!(码_对端未知, "E_TRANSPORT_PEER_UNKNOWN");
        assert_eq!(传输策略错误::明文远端.错误码(), 码_明文远端);
        assert_eq!(传输策略错误::对端未知.错误码(), 码_对端未知);

        assert!(
            传输策略错误::明文远端.to_string().contains(码_明文远端),
            "文案必须带同一标识，实际: {}",
            传输策略错误::明文远端
        );
        assert!(
            传输策略错误::对端未知.to_string().contains(码_对端未知),
            "文案必须带同一标识，实际: {}",
            传输策略错误::对端未知
        );

        // 与判定表联动：被拒时给出的码就是上面两个稳定值（不是第三处字面量）
        let 被拒 = 判定策略(传输类别::明文, None).expect_err("明文 + None 必被拒");
        assert_eq!(被拒.错误码(), 码_对端未知);
        let 被拒 = 判定策略(传输类别::明文, Some("192.0.2.7:1".parse().expect("合法")))
            .expect_err("明文 + 非回环必被拒");
        assert_eq!(被拒.错误码(), 码_明文远端);
    }

    /// 接线判据：`传输流::判定策略()` 必须走全局判定表（防"表对了、接线写反了"）。
    ///
    /// **F4（`t103` 清理）**：这里原先还有一句
    /// `assert_eq!(判定策略(流.类别(), 流.对端地址()), 流.判定策略());` —— 那是**定义恒真**
    /// （方法体就是这一句），**永远不可能失败** ⇒ 已删除。判别力对照改放在**自由函数**的
    /// `None` 两格上（见下），方法级只保留**可失败**的那条断言。
    ///
    /// ⚠️ **为什么方法级没有更强的对照（诚实标注）**：可构造的 `传输流` 形态只有 `内嵌`
    ///（`明文` 需要真实 `TcpStream`，而本机连出去的 `peer_addr` **只可能是回环** ⇒ 与 `内嵌`
    /// 同为 `Ok`）⇒ **单测里造不出"方法返回 `Err`"的对照**。`内嵌 ⇒ Ok` 这条仍**可失败**：
    /// 若有人把方法实现改成"`对端地址()` 为 `None` 就拒绝"（很现实的写错方式），本条立刻失败。
    /// 非回环明文的负向路径由 `src/server/core.rs` 的 `F2_…` 测试**真跑**（真 socket）。
    #[tokio::test]
    async fn ac3b_内嵌流经accessor判定为允许() {
        let (客户端, _服务端) = tokio::io::duplex(64);
        let 流 = 传输流::内嵌(客户端);
        assert_eq!(
            流.判定策略(),
            Ok(()),
            "内嵌流没有对端地址（None）但类别＝内嵌 ⇒ 必须允许（不得套用明文那一格）"
        );

        // ★ **判别力对照（换输入必须变）**：同一个 `None` 对端、只**换类别**，结果必须不同
        // ⇒ 证明 `None` 是按**类别**分派的，而不是"`None` 一律放行"（那会毁掉 §7.1 第 4 行的
        // fail-closed）。三条断言互不重复：两条定值 + 一条**变化**判据。
        assert_eq!(判定策略(传输类别::内嵌, None), Ok(()));
        assert_eq!(
            判定策略(传输类别::明文, None),
            Err(传输策略错误::对端未知),
            "明文 + None 必须 fail-closed"
        );
        assert_ne!(
            判定策略(传输类别::内嵌, None),
            判定策略(传输类别::明文, None),
            "换输入必须变（判别力对照）"
        );
    }
}
