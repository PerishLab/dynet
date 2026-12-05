# Dynet

开始工作前与交付或关闭 Issue 前，请阅读规范的 [PerishLab delivery governance](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)。该文档拥有全组织范围的 Issue、Pull Request 与验收政策；本文件仅保留仓库级约束，不重复抄录组织政策。

## Question

如何在不自建线协议、不在远端运行任何服务的前提下，让操作者本机（及已声明的转发源）流量经 TUN 与真实域名 DNS 入站，按清单规则把目的分流到可并发使用的商业订阅节点池，并在 OpenWrt `dynet-gateway` 上以成对信封完成提交确认与超时回滚？

## Responsibility

Dynet 是操作者个人 VPN 管理工具：流量从 TUN 进入、经真实 DNS 决议后离开，并发使用商业订阅节点；路由目标是池而非单节点。本仓不定义自有线协议，也不在对端运行任何东西。

Secrets 持有 age 加密、minisign 发布者认证、v1 信封、HTTP/TLS、订阅等待与设备报告。Dynet 持有配置解释、物理套接字绑定、耐久本地状态与主机应用。Hardrig 持有机器事实。Wharf 持有包身份、签名、源与核验。

- `crates/lib`（`dynet-core`）拥有共享语义内核与契约。
- `crates/api` 拥有可复用 API 面，并持有路由、DNS、账本与捕获策略。
- `crates/cli` 拥有命令语法、用户输出与服务编排。
- `crates/host`（`dynet-host`）拥有原生包设备、接口/套接字绑定，以及 Windows IP Helper、WFP、known-folder 与 SCM；Linux、macOS、Windows 实现均在此 crate，并拥有 unsafe 主机调用。
- 依赖方向为 `cli -> api -> lib`、`api -> host`；Windows CLI 服务分发器也依赖 `host`。Host 不依赖产品策略或命令编排。API 独立于 CLI 呈现。仅在行为与所有权已明确结算后才新增产品词汇。

## Invariants

### 词汇、清单与节点池分流

`Cluster` 是按供应商与落地手写的粗桶（通常四五个）：给 DNS 一个视点、给选择一个集合，不标识节点。同一 cluster 内节点对视点返回的地址可互换。

`Capability` 声明出站能承载什么；`Carriage` 命名出站实际说的协议：`Relay` 是把数据报包进节点自己的流（本仓所说），`Absent` 是仅靠流到达的协议；`Native` 与 `Associate` 保留语义但尚无生产者。

`Front` 是流首先登船的节点，说 VMess 或 VLESS over REALITY；出口经任意 front 到达，因为出口看见的是流。VLESS front 在未说数据报前 `Carriage` 为 `Absent`。

REALITY front 仅在服务器证明持有声明密钥时接受：session id 携带客户端对整个 hello 的封印，回来的证书必须是服务器在共享秘密下对自己 Ed25519 密钥的 HMAC，并在其下签名完成。其他证书视为中继握手目标，会话拒绝且永不承载。hello 形如当前 Chrome：GREASE、乱序扩展、同一 X25519 密钥上的混合 ML-KEM+X25519 份额与纯 X25519 份额。

唯一说的流是 `xtls-rprx-vision`，严格跟 Xray 分帧：首包在节点身份下填充，内层 TLS 1.3 后两侧改为在外层会话旁原样拷贝内层记录；无内容的服务端记录是填充并跳过。`dynet carry` 拨一个节点（可选经一个出口），取出口地址或把一条本地连接中继到目标；它是在主机上检查 front 的探针，因为工作站自身隧道客户端会按名改写目的。

`Manifest` 是唯一输入，以一份 JSON（`version` 1）声明 `nodes`、`clusters`、有序 `rules`、`fallback` 与 `drain`；任一部分错误则整份拒绝。可选 `generation` 是非空字符串作者标签（如 `"probe"`、`"pixel-full"`），与交给 `secrets publish` / `secrets seal` 的单调整数信封 `--generation` 不同层。`dynet check` 在封存前本地校验业务配置或清单并给出可行动诊断。节点嵌套材料以点名读取（`tls.reality.public_key`）。`dynet-api` 在加载时检查每个池节点都能 front 一流、每个出口都说 Shadowsocks 2022。机器事实（实例、席位、来源）留在配置，不进清单。

Cluster 恰取三形之一：列出 `nodes` 或经 `members` 取某供应商全部节点的池；`pool` 指向池且无其他字段的别名；或 `via` 某池到一个固定 `exit`。别名不能再指别名，front 不能经别名到达，路径只有一层。仅池可带 `bound`（如 `10m` 亲和窗）或 `probe_exit`（必须是该池 front 的某 cluster 出口）。`disabled` 保留声明但拒绝其一切决定。Cluster 由声明产生，不从供应商标签推导。`drain` 从列出它们的池中移除节点或某供应商全部节点；供应商是节点自己的 `provider`，或标签 `/` 前的主机部分。这是唯一操作者干预，没有 pin。

`Bearing` 为 `Stream` 或 `Datagram`。Cluster 在任一节点能承载数据报时即可承载；数据报选择只在那些节点内进行。节点站立按 bearing 分开记录：数据报静默只丢掉数据报权重。没有预先探测 carriage；第一次真实请求就是测量。默认在池内铺开；亲和是例外，由池的 `bound` 声明。

实例名派生不得共享的规则优先级、套接字 mark 与路由表号。本产品自有流量以实例名派生的 mark 盖在每个自开套接字上；实例规则之前的规则把已标记流量送主表，防火墙表在重定向前接受它，豁免命名的是流量而非账户。

规则按序匹配，先中者胜；每条恰点名 `exact`、`suffix` 或 `holds` 之一及其 cluster。一名或前缀只属于一条规则。`fallback` 为 `direct` 或任一已声明 cluster。无匹配规则的 DNS 问句：`direct` 走上游；cluster fallback 经该 cluster 解析，并在回答前记录与捕获已签发地址。运行服务只经已发布 Secrets SDK 加载完整加密配置。坏候选保留已确认策略；未变池的站立与已签发地址账本在替换后仍在。SIGHUP 请求对账。

一个纯函数由清单、账本、调用方给出的名、地址与 bearing 决定目的，第一适用行胜出：

1. 目的自有名或规则声称的供应商公开名走该规则 cluster。
2. `holds` 内地址走其 cluster。
3. 目的自有未声称名即使在已签发地址上也走 fallback；`direct` fallback 则直接离开。
4. 账本签发的地址走签发时 cluster，flush 释放后直接离开。
5. 其余走 fallback。

Cluster 在禁用、无可用节点或不能承载所求数据报时拒绝。

规则声称的目的自有名若地址从未由账本签发，则按名经节点拨号并记 `aim=`：调用方地址可能来自其他解析器。已签发地址保持其地址。`direct` 表示 Dynet 在自有 mark 下亲自拨目的；数据报永不从此直接发出，决定为 `direct` 的数据报被拒绝。保留段 `0/8`、`10/8`、`100.64/10`、`127/8`、`169.254/16`、`172.16/12`、`192.168/16`、`198.18/15`、`224/4`、`240/4` 永不声称、签发或回答：重叠的 `holds` 拒绝清单，账本不记录，回答中予以剔除，若无其余地址则该名失败。

加密清单中 Shadowsocks 2022 出口带 `"uot": 2` 时，其 `via` cluster 启用 IPv4 UDP：front 打开普通已认证流到出口，出口再为原目的打开 sing-box UoT v2 连接流。普通 VLESS front 仍只承载流。缺声明则该 cluster 的 UDP 路径拒绝。禁用、drain 或失败路径不得回落到直接 UDP。分流器把 TCP/UDP 映射分开键控并拒绝分片 IPv4 UDP。每个 UDP 关联持一个目的，共用连接预算、有界通道与电路取消。UoT 响应仅以完整数据报、在 IPv4 载荷限内投递。中继 cluster 的 UDP 结果与 front 池的流结果分开记录。

分流器只聚合决定为 direct 的组播数据报与作为 Unborne 拒绝的数据报。首次事件保留原由；60 秒单调窗口汇总 seen/suppressed、相对首末时刻与进程内窗口号。最多 128 个 cluster/port 桶与两个类别溢出桶。溢出仍显式分类，饱和计数报下界。单事件与空窗口不发冗余摘要。一秒工人 tick 与有序退出冲刷待发摘要；进程中止可能丢掉未完成窗口。这些统计不是耐久审计。计数失败报告一次 unknown 且不改变拒绝。格式化 sink 在数据锁外运行。分流器对新建、已捕获、合格的单播 UDP 流，在路由显式 unborne 或不支持直接 UDP 时返回 ICMPv4 Port Unreachable：回给调用方，引用原 IPv4 头（含选项）与 UDP 前八字节。组播、看似广播的地址、分片、畸形头与无关联 UDP 端口无反馈。每分流器一秒窗口最多 16 条回复。ICMP 是经设备的本地反馈，永不打开路由。

### 真实 DNS 入站、账本与别名

被捕获查询从调用方写入的地址回答。防火墙表把它映射到一个固定席位，解析器绑定同一席位，使回复带有连接跟踪所期望的源。席位是 span 自己的首地址而非回环。

解析器席位在确认应用前同时占用 UDP 与 TCP 的同一地址端口。TCP 问句使用 DNS 长度分帧，保留连接复用与流水线，并共享 UDP 的策略、缓存、耐久账本及独立的直连/代理请求预算。最多 32 条 TCP 连接；空闲输入最多等 30 秒，已开始的帧最多 2 秒；写也有 2 秒完整帧期限。直连 TCP 问句使用带 mark、电路绑定的 TCP 上游。失败的已准入查找在策略仍允许响应时回答 SERVFAIL，永不改走直连回退。只读席位观测要求两种传输都在。从他处转发的查询只在 prerouting 且仅从已声明源捕获；无声明源则无 prerouting 链。

答案永不在承载它的路由存在之前到达调用方。存储可在自身寿命之后仍提供记忆答案并刷新；在从记忆说话前，解析器核验账本仍持有即将点名的每个地址，否则重新签发。每次使用节点都点名该节点。

从 `ClientHello` 读到的服务器名是调用方真正要到达的名：解析器跨 TLS 记录重组 hello，走到扩展并精确索取仍需字节；完全不能用的 hello 拒绝而非猜测。带着 encrypted client hello 的名是供应商公开名，规则可像其他主语一样点名它。在客户端先说 TLS 的端口上，流在选节点前被 peek 而非 read；内核 peek 把字节留在原处。Peek 有界；首字节反复不可读的目的停止再 peek。线上读到的名作为目的自有名进入决定，或在 ECH 旁路时作为供应商公开名；地址字面不是名。它与账本为该地址签发的名不一致时必须说出来。

账本按地址记录签发过的每个名（最多 32；第三十三个使条目 `crowded`）、cluster、签发/过期/保留至。条目仅在 `max(TTL + 120 s, floor)` 已过且对该地址无会话站立时离开；floor 是加密 `retain`，通常 24 h。变更后的 floor 只约束其后签发的条目。账本与已应用配置指针一起提交到私有 `<state>/<instance>.control/checkpoint`。DNS 地址记录在对应回答之前耐久，包括记忆命中。无效或缺失既有状态拒绝启动。没有旧账本文件阅读器或明文清单路径。

内核表对账本对账，从不被信任为权威：settle 一次 `ip -batch` 补缺删多余，再读回并把短缺报错。清单恢复或替换时，cluster 已不存在的条目按现规则对其名重判：仍被声称的一名保留地址并迁到该 cluster；无声称名则释放；`crowded` 永不释放。`dynet flush NAME|ADDRESS|PREFIX [--dry]` 按需同样重判。释放条目决定为 `direct`，会话结束后离表。命令经 `/run/dynet/<instance>.flush` 往来，每秒轮询，因为本产品不声明监听。运行服务对每个节点的看法写到 `/run/dynet/<instance>.standing`，由 `dynet standing` 读回。

受管地址查找在原 cluster 下跟随可达 CNAME/DNAME，链最多十六边。发布的真实 IPv4 RRset 属于原问句名，寿命含路径上每个别名；仅可达地址进入路由账本。受管 AAAA、HTTPS、SVCB 保持空结果。显式别名检查与不可表示元数据得 REFUSED。本地构造的回答清除 AD。直连与具名 cluster 都在精确别名目标贡献证据。新的冲突证据在拒绝前耐久记录。发布回答前（含记忆命中或刷新）在账本与策略锁下复核。私有控制目录在 checkpoint 旁保留 origins/bindings 与 origins.enabled；不可读或缺失已初始化的绑定文件拒绝启动。备份恢复须保全整个目录。较旧二进制保留地址保管但不强制别名所有权。

指派给 cluster 的 DNS 问句不给 IPv6 地址或 HTTPS/SVCB 提示。直连问句保留上游 IPv6 与提示。本产品承载 IPv4。转发最多 256 个并发 TCP/UDP 会话，Unix 上再留 128 个文件描述符空闲并按每会话 12 个预算；描述符上限使转发容量为零则拒绝启动。DNS 独立预留 16 个直连与 16 个代理请求；超额有效请求得 SERVFAIL 而无直连回退。会话映射表最多 4096 项，30 秒安静后回收未建立的握手。空闲开放 TCP 流保留；任一侧结束后对侧仍可带数据，但 30 秒无流量结束半关闭会话。丢弃转发链路会关掉其拥有的套接字。

### 加密配置、确认态与成对信封

配置是完整的已签名、age 加密文档，从文件或 Secrets API 加载；既有明文配置不被接受。设备 age 身份在该设备上、管理员私有目录中生成：`dynet identity --output ABSOLUTE_PATH` 不覆盖已有文件，只打印公钥 age 接收者。本机 bootstrap 为 JSON，未知字段拒绝。`baseUrl` 选 Secrets API 源；`bootstrap` 提供 1–8 个物理 IP，不关闭 TLS 主机名、SNI 或公共根校验。控制请求永不经被捕获解析器或业务节点。SDK 传输禁用重定向与环境代理。明文 HTTP 仅限字面回环且源必须连到该精确回环地址。部署使用 HTTPS。

备选源 `{"kind":"file","path":"ABSOLUTE_ENVELOPE_PATH"}` 读同一已签名加密信封。Bootstrap、身份、bearer 与文件源使用绝对路径与受保护祖先；引用不是参数中的秘密值。状态根必须私有：Unix 上 root 所有、mode 700；Windows 服务 ACL 仅 Administrators 与 LocalSystem。Bootstrap 与密钥文件要求同等私有保护。交互检查可用当前用户私有保管；服务安装与工人要求机器保管。文件须为常规、单链接，不是符号链接或 reparse；祖先不得授予不可信替换或所有权。Windows ProgramData 祖先上普通的子创建权限可接受；产品自己的目录另行私有。载荷与信封继承 SDK 的 1 MiB 与 4 MiB 界限。解密解析错误被掩蔽；节点材料不出现在 `Entry`、`Declared` 与外层调试输出。

`manifest.generation` 不得为整数；非字符串或空白立即失败并诊断 `secrets publish/seal --generation`。`dynet check` 强制 1 MiB 载荷界、业务配置模式、清单校验与 front/exit 检查，打印无节点凭据。运行时 `Payload::read` 保留掩蔽错误。发布者加密使用可信登记的接收者；签名私钥留在运维者处；API 只持公钥，永不持设备解密密钥。

每个实例拥有 `<state>/<instance>.control/`：`lock` 是排他进程租约；`initialized` 区分缺失 checkpoint 与新登记；`checkpoint` 原子提交信任、已收/已校验/已应用收据、已签名撤销栅栏、保留配置指针与已签发地址账本；`<sha256>.envelope` 只存已认证密文或已签名 revoke。没有明文节点缓存或解密临时文件。Checkpoint 界 16 MiB。写用新私有文件、sync、原子替换并在 Unix 上 sync 父目录；Windows 替换请求 write-through。失败永不报告未确认的应用。损坏/缺失既有状态或变更的登记信任指纹拒绝启动。另一实例进程不能共享租约。

信任指纹绑定 target、publisher、recipient 与本地 minimum。API 源或访问令牌轮换不改发布者信任。替换身份、发布者、epoch 或 minimum 是显式重新登记。设备本地 generation floor 可由载荷随后拒绝的已认证信封推进；未认证响应永不推进。同代不同摘要是冲突。收到坏的 generation 9 可以让已应用的 generation 5 继续有效。离线启动重新认证那份精确已应用信封。网络或心跳失败不加租约：最后确认配置无限期有效。已签名撤销自收到起就是耐久栅栏，即使主机应用尚未成功；只有成功应用更高配置才移除。撤销启动保留先前已知保护与已签发地址，拒绝业务 DNS 与新捕获连接，保持控制连接可用，永不把旧节点凭据当离线回退。撤销期间不扫过期签发，flush 拒绝。

有界专用控制工人拥有源 I/O、订阅等待与心跳。文件输入每秒检查一次；URL 订阅用 SDK 十秒条件等待。包循环不做控制 HTTP。启动时设备、捕获投影与解析器/监听套接字必须先成功，才提交初始应用或通知 Windows SCM ready。更新时先准备新语义策略与重判账本，投影并核验新旧受保护目的之并集，成功后一次 checkpoint 提交配置与账本。应用失败保留已确认策略。耐久失败关闭其连接电路并停工人，主机保护保留。池站立在池成员未变时存活。每个流的物理套接字在能发送协议凭据前登记。撤销关闭出站与被捕获客户端套接字，禁止新电路票，并在承认 revoked 前阻止迟到的 DNS/数据报回复。恢复创建新电路。被替换策略的 DNS 响应扣留。

报告区分 received、validated、applied、failed、revoked。`applied` 表示设备确认了受保护的本地应用；服务器报告是客户端声称，不是硬件证明。拒绝 API 令牌停止控制访问，不声称离线设备已停。失败不释放已确认缓存，也不把已声称目的改成 direct。

`dynet --instance dynet0 --state ABSOLUTE_STATE seed --bootstrap ABSOLUTE_BOOTSTRAP --issued ABSOLUTE_LEDGER` 显式初始化缺失的加密 checkpoint。管理员提供当前原生账本序列化的冻结私有账本。未知或静默正规化的记录拒绝。SDK 在初始化前认证并解密完整配置。首个 checkpoint 一起提交 received、validated 与每条已签发记录；applied 在主机就绪前保持缺失。该命令不改主机保护、服务或源文件，不发现历史路径，不读遗产格式。所有使用节点的诊断（`carry`、`resolve`、`reach`、`spread`）接受 `--bootstrap`，使用同一已认证、generation 感知的源与私有实例租约，针对离线实例运行。原始 `exit --secret` 与明文 `--manifest`、`--upstream`、`--retain`、`--ledger` 路径已移除。服务安装只捕获可执行文件、解析后的绝对 bootstrap、状态根与机器事实。Cutover 是显式操作：停旧服务但保留其保护，经离线自有迁移把已签发账本送入新 checkpoint，置备私有登记并发布完整加密配置；核验新服务及其精确分发后删除先前明文清单。残留 `<state>/<instance>.ledger` 拒绝新启动。

Linux 网关（如 OpenWrt `dynet-gateway` 实例 `split` 与 `pixel`）上，`dynet cutover` 把文件源策略切换包进路由器本地 commit-confirm 事务，不改 `secrets` 信封线格式或单调 generation 反重放。

`dynet cutover arm --bootstrap PATH --candidate PATH --rollback PATH --window SECS` 要求 `file` bootstrap 与严格私有保管（状态目录 `0700`、常规单链接文件 `0600`，默认 root 所有；`--user` 选当前用户私有保管供隔离非 root 夹具演练）。对 bootstrap 发布者与设备身份认证并解密 `candidate`（generation `N`）与 `rollback`（generation `N+1`），并以 `Payload::check` 校验两份解密载荷。要求 `rollback.generation == candidate.generation + 1`、`candidate.generation > current_floor`，且 rollback 载荷与当前已确认策略语义等价。在 `<state>/<instance>.cutover/` 暂存两份信封私有副本并持久化带随机 32-hex 事务 id、阶段 `armed` 的 `state.json`。另一事务活动或残留 `failed`/`unknown` 时拒绝 arm。

`dynet cutover apply --id TX_ID` 在触碰活动信封前把 `armed -> applying`，带内核 `boot_id` 与单调 `CLOCK_BOOTTIME` 截止。经 `setsid` 分离、忽略 `SIGHUP`、空 stdio 生成 `dynet cutover watch`，等到就绪握手与活 PID 后才把活动目标信封原子换成 `candidate`（`gen N`）并 `applying -> active`。截止工人不能就绪则永不安装 candidate。

`dynet cutover confirm --id TX_ID` 要求精确 `TX_ID`、阶段 `active`、同一 `boot_id` 上未过期单调截止，以及（当 checkpoint 存在时）已确认 `applied` 收据匹配 `candidate`（`gen N`）。转入 `confirmed`，解除监视并删除暂存信封。

显式 `dynet cutover rollback --id TX_ID` 或截止到期（由分离 `watch` 或重启后一次性 `dynet cutover reconcile` 观察）经 `reverting` 把暂存 rollback 信封（`gen N+1`）原子装到文件源，使运行工人零重启热加载，并核验 checkpoint 收敛到 `gen N+1`。核验收敛转入 `reverted` 并清理暂存；安装失败或未确认热加载转入 `failed`/`unknown`，保留 `state.json` 与暂存 rollback，直至 `dynet cutover clear --id TX_ID`。生产 OpenWrt 滚动要求隔离夹具演练与显式操作者评审。

可选 `projection` 对象在 v1 加密业务配置内启用单向只读 Mihomo YAML 渲染（`dynet-api::project`），不导入第三方订阅，也不向 `secrets-api` 暴露明文。每接收者声明唯一 ASCII 名与至少 16 字节（建议 32）`seed`，持于 `Zeroizing` 并从 `Debug`/错误中 redact。槽令牌为 `Base64URL(HMAC-SHA256(seed, "dynet.project.v1:" || slot))`，`slot = floor(unix_time / path_interval)`；活动匹配覆盖当前槽及最多 `grace_slots` 个前槽，常数时间比较。`dynet project serve` 只绑定回环，经 `dynet-api::control::Session` 加载已认证加密配置，纯内存渲染（每 `content_interval` 轮转候选腿序，把两跳 `via` 展开到 `dialer-proxy`，尊重 `drain` 与 `disabled`，`ipv6: false`），对未知路径或已签名撤销立即 `404`。`dynet project url` 从操作者本地载荷离线导出活动（及可选 grace）URL。每接收者 256-bit `path_seed` 活在加密 `projection` 载荷段内。

### 捕获边界、nftables 与平台

捕获范围由流量来处决定，是机器事实而非参数。本机自有流量默认捕获；Linux 可设 `DYNET_LOCAL=false` 只捕获已声明转发源，并拒绝空源范围。该模式把本机路由与输出 DNS 留在捕获外，不要求主机解析器所有权；`DYNET_SOURCES` 仍命名转发范围。从他处转发的流量只从已声明源前缀捕获。范围是逗号分隔的 `DYNET_SOURCES`。分数在每个调用方之间共享；一个客户端请求降权的节点对所有调用方降权。

本机自有发送经 redirect 走同一席位，因为本地产生的包从不经过交接钩子；规则匹配路由已选的接口。流因此不再碰设备，设备上剩下数据报。内核交出的转发连接已带自己的目的：透明席位从套接字本地地址读取，无合成对等改写。席位默认关闭，除非声明端口。当 transit 端口与源一并声明时，本产品自行安装转向：mangle 规则标记转发流并交给透明席位，在分流之前有自己的规则，以及一张带一条本地路由的表。转发流被引导，因为内核能交出目的；转发数据报与本机自送仍走设备。端口 53 排除在转向外。实例名派生四个不得碰撞的数：规则优先级、豁免自有套接字的 mark、分流读取的表、transit 使用的表与 mark。`Span` 是 Dynet 在主机上占据的地址范围，经配置注入；其首地址是设备所戴，上半区中点是被改写会话携带的合成对等。没有假地址空间：DNS 答案是真的，规则在问名时匹配，名经该 cluster 解析。

本产品 fail-closed：未走自有拆除而停止时规则仍在，调用方遇见的是洞而非直连路径。被转到绕路的目的不得回退从本机自有地址离开。因此 `doctor` 必须能看见：设备、防火墙表与规则在安装它们的进程走后仍在，不能证明什么；能证明的是解析器席位是否被持有。无人持有的席位旁装着已安装规则报 stranded 并拒绝。因缺地址而失败的 bind 不是监听证据，读作沉默。

Linux 捕获面只安装/删除以实例名为名的 `nft` `inet` 表（`table inet <instance>`）：本机捕获时在 `output` NAT hook（priority -100）接受自有 mark，并把 TCP/UDP 53 DNAT 到 span 席位；已声明源时在 `prerouting` 对 `ip saddr` 做同样 DNS DNAT；声明 transit 时另加 prerouting mangle steering，对源 TCP（`dport != 53`）置 mark 并 `tproxy` 到透明席位。拆除只 `nft delete table inet <instance>`。本仓不拥有主机 `fw4` 全局规则集，不刷新全局 nftables，不管理 `ipset`，也不在本机运行 `sing-box`。远端 Shadowsocks 2022 出口的 UoT v2 由对端 `sing-box` 实现。

封闭 OpenWrt APK v3 面向 `aarch64_cortex-a53`，声明用户态前置 `ip-full` 与 `nftables-json`；安装不携带服务、凭据或流量准入，TUN/内核支持与网络生命周期仍是分开的前置。Linux `divert --unit --procd` 用实际可执行文件与显式状态根渲染仅转发的 procd 工人定义，携带已解析端口、span、sources、transit 与 bootstrap 引用，不读凭据、不改主机。procd 拥有前台监督、有限 respawn 与十秒终止界，无 core dump、512 文件描述符、512 MiB 地址空间顶。定义无启动顺序，也不执行 `up`/`down`。停或崩工人保留其保护；进程监督单独既不证明就绪，也不证明清理静止。

`crates/host/resources/wintun.dll` 是官方 Wintun 0.14.1 amd64 二进制（`https://www.wintun.net/builds/wintun-0.14.1.zip`，归档 SHA256 `07c256185d6ee3652e09fa55c0b673e2624b565e02c4b9091c79ca7d2f24ef51`，DLL 由 WireGuard LLC 签名，DLL SHA256 `e5da8447dc2c320edc0fc52fa01885c103de8c118481f683643cacc3220dafce`），旁携 `LICENSE.txt`。摘要钉在 `crates/host/src/windows/device/resource.rs`；二进制编译期嵌入，仅在匹配后写到 `dynet.exe` 旁再从那里加载。构建与运行时不抓取。适配器以实例名、隧道类型 `Dynet` 与由该名派生的 GUID 创建。平台缺少 Linux 路径所用机制时，该调用只为 Linux 编译，他处拒绝：套接字 mark 与透明席位是 Linux 的。

Windows 只捕获本机。IP Helper 为已签发 IPv4 地址与 held 前缀装路由，替代 Linux 每实例策略表。自有套接字经 `IP_UNICAST_IF`/`IPV6_UNICAST_IF` 绑定物理上行，上行每五秒刷新。NRPT 把根命名空间送到解析器席位 53 端口。WFP 阻止其他 53 端口流量并保护每个被捕获前缀，允许经隧道与来自本可执行文件的流量。其 provider、sublayer 与过滤器有实例派生身份。墙在捕获路由与答案之前安装，路由与过滤器投影都读回。捕获失败扣留 DNS 答案。持久 WFP 过滤器与 NRPT 在进程被杀后仍在。再次启动事务性替换规则，不先降低旧保护。`down` 停止具名服务并显式移除保护。转发捕获、透明席位与 `--bare` 在 Windows 上拒绝。

SCM 启动服务，失败五秒后重启，仅在包设备、投影与解析器套接字就绪后接收就绪。停止结束工人并降低保护；关机保留持久保护供下次启动。机器管理器把可执行入口装在 Windows Program Files `Dynet/bin`，版本席在 `Dynet/versions`。状态默认 ProgramData 下 `dynet`；查找失败拒绝，不猜测盘符或探测历史目录。`--state` 或普通 `DYNET_STATE` 级联层选一个绝对根，覆盖账本、服务日志、运行快照与 flush 通信，运行文件在 `run`。SCM 在登记时捕获实际可执行文件与解析后的绝对状态根。实例 `.log` 记录服务事件，不含协议材料。安装不发现或迁移旧用户席；获准的本地迁移置备机器私有 bootstrap/key ACL，保全已签发账本，替换服务登记并在校验后移除旧席。Linux 默认 `/var/lib/dynet` 与 `/run/dynet`；显式根使用自己的 `run` 目录。基于名的边界依赖调用方使用解析器席位。

Apple Silicon macOS 使用原生 utun 控制套接字。实例派生稳定 utun 单元；被占用则拒绝。包设备剥离并供给四字节网络序地址族头。解析器席位有一条自有回环主机路由，显式拆除时移除。主机 IPv4 路由只捕获已签发地址与 held 前缀。自有套接字以 `IP_BOUND_IF`/`IPV6_BOUND_IF` 绑定物理默认接口，每五秒刷新。实例拥有系统通配符之下一条 `com.apple/dynet-<instance>` PF anchor，永不替换根规则。捕获表在路由与 DNS 答案前核验。PF 保护与已保存系统 DNS 设置在进程死后仍在，即使内核移除了死 utun 与路由。显式服务停止或 down 仅在仍匹配 Dynet 设置或原值时恢复已保存 DNS，只移除实例 anchor/table 并只释放其 PF enable 引用。另一所有者改过的 DNS 拒绝恢复。缺失系统通配符拒绝启动。

PF 暴露套接字用户身份：根服务自身物理绑定的流与数据报豁免，这也豁免其他 root 所有套接字。保护为普通用户应用核验，不声称约束 root 进程。解析器席位即使对 root 也阻断离隧道。声称名与 Windows 一样抑制 IPv6 与 HTTPS/SVCB 提示。应用 DoH、另行取得的 IPv6、转发捕获、透明席位、bare 捕获与链式 UDP 在此 macOS 实现之外。

状态默认 `/Library/Application Support/Dynet`，运行文件在 `run`。一个绝对 `--state` 根覆盖账本、日志、运行时、DNS 恢复与 PF 引用状态；launchd 捕获该根与实际可执行文件。操作者经共享管理器把机器程序/版本席显式装到 `/Library/Dynet/bin` 与 `/Library/Dynet/versions`。根 LaunchDaemon 拒绝用户可写的可执行文件或祖先，要求 root 所有、mode 600 的私有 bootstrap 与引用密钥。它在启动时启动，并在 launchd 五秒节流后重启失败。工人收到 stop/shutdown 信号时保留保护；显式 service stop/down 在卸载后执行拆除。卸载也移除其拥有的 property list。服务日志含事件而非协议材料。

`DYNET_RECORD` 把连续分流接入有界异步诊断，命名工人用户所有、mode 0700 的绝对私有目录；他平台拒绝该选项。Procd 单元生成仅在选中时携带该设置并启用 stdout 捕获。单元渲染不访问该目录。生产者不做文件或 sink IO，最多向非阻塞队列提供 256 条记录，转义诊断文本裁到 512 ASCII，并附实例、PID、序号、单调 uptime、分类、detail 与截断字段。分离写者拥有 stdout；阻塞输出不能拖住转发或模式到期。满队列与失败写累计饱和丢失计数。关闭不排空或 join 被阻塞的写者。

Brief 模式保留已识别失败与未知文本，抑制已识别的例行成功；这是保守文本分类，不是类型化严重性契约。独立监视每 250 ms 轮询 `detail.until`。该文件须为工人用户所有、mode 0600、常规、别处未链接且非符号链接。其整数截止用 Linux boot uptime，最多超前 300 秒。缺失、无效、过期或过长控制选 brief。启用 detail 无需重启工人。目录保管失败拒绝诊断初始化；随后控制或输出失败保留转发。操作者在启动工人前置备私有 RAM 目录。

活动 Linux 记录目录还在 brief/detail 两种模式启用结构化 DNS 与路由证据：`class=evidence truncated=false` 后跟至多 768 字节紧凑 JSON（`v=1`、正 assignment `generation`、`unix_ms`）。接纳问句或选择路由的快照提供 generation。无效时钟或 generation、超预算记录与队列/写者失败计入丢失。`dns` 头携带规范化 `domain`、数值 `qtype`、`dns_id`、`policy`（direct 或 cluster）与匹配 `rule`（default、exact 或 suffix）。`binding` 按 boot 身份、实例、PID 与 `dns_id` 接到头；一份回答的所有行共享事件时间与 generation。头给出 `binding_count` 与超出前 32 条的 `omitted`。`route` 携带 `transport`、目的 `address`/`port`、`ground` 与 `policy`；选中 cluster 记录 `front`，两跳再记 `exit`。普通选择 `scope=flow`；限速 ICMP 拒绝路径用 `scope=packet_sample`。`observed_name` 来自该 TCP 连接上显式出示的目的名。ECH 外层名与账本猜测不能标识连接域名。捕获外的直连流量不可见。至多 64 UTF-8 字节且仅含字母数字、空格、下划线、点、斜线或连字符的 cluster/node 标签可投影，否则 `labels_omitted=true`。结构化记录永不拷贝包体、URL、客户端地址、查询串、密钥或出站连接参数。

部署的网关收集器是独立操作者服务。它在有界私有 RAM 文件中保留两条原生流与两条 DNS 前端流。前端查询序号与原客户端属于 dnsmasq；Dynet 观察转发器。跨这些流按名与时间匹配是推断，不是精确客户端到流标识。收集器重启可能重放共享 syslog 环；现场导出可能有轮转缺口或重复。运行时文件在工人重启后仍在，路由器重启则消失。

`plumb.toml` 声明产品 `dynet`、权威 `https://releases.dynet.perish.uk` 与单一二进制 `dynet`（Linux GNU 与 Windows MSVC 于 x86-64、macOS 于 Apple Silicon、Linux musl 于 ARM64）。工作区版本 `0.0.0`；`crates/cli` 经 `plumb::identity!("DYNET")` 携带发布身份区。发布遵循 Plumb 生命周期；wharf 发布之。稳定版 changelog 进 Depot。`[windtun]` 声明用例 `dynet-udp`。Ectropy 对 `crates/host/src/windows/device/resource.rs` 授予 `embed`，并对所列 Windows/macOS/procd 路径授予 `environment`。

## Non-goals

- 不定义自有 VPN 线协议，不在远端运行节点、控制面或本机 `sing-box`。
- 不导入、抓取、解析、转换或聚合外部订阅。
- 不接受明文配置、旧账本文件阅读器、历史目录发现或明文回退。
- 不做 pin，不按调用方分割站立。
- 不在本机管理 `fw4` 全局规则、`ipset` 集合或刷新全局 nftables。
- Windows/macOS 不做转发捕获、透明席位或 `--bare`。
- 不声称任意应用 DoH、另行取得的 IPv6、链式 UDP 或 macOS 上 root 进程已被捕获边界约束。
- 不把服务器报告、签名、解密或设备心跳当作已应用或离线设备已停的硬件证明。
- 不把进程监督当作就绪或清理静止的证明。
- 不为「看起来完整」添加占位协议生产者（`Native`/`Associate`）或假地址空间。

## Authorities

- [DESIGN.md](DESIGN.md)：登记、bootstrap、发布、离线恢复、确认态、应用与报告、命令与 cutover、两跳 UDP、拒绝报告、解析器传输、Linux 诊断、DNS 别名所有权、成对信封 cutover 与只读客户端投影的权威契约。实现与本章程均须遵守。
- [README.md](README.md)：面向操作者的产品边界、Windows/macOS 服务入口、状态目录保管、会话/DNS 预算与捕获范围的公开介绍。
- [plumb.toml](plumb.toml)：仓库布局白名单、`[identity] ns = "dynet"`、发布权威与目标、`[windtun]` 与 Ectropy 授权。
- [PerishLab delivery governance](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)：组织级 Issue、PR 与验收政策。
- `--help`、源码与测试回答调用与行为细节；本文件不复写这些表面。

### Gaps

macOS 内核 PF 死锁未由会话限制修复（issue #68）。两跳 UDP 的正式发布资格与 Windows 消费属 Dynet #149。OpenWrt 流量准入仍需候选 APK、网关转发检查，以及代理失败时的独立 WAN 观察。解析器 TCP 修复源于 #152；原生整源准入仍需单独操作者窗口。应用 DoH 与独立取得的 IPv6 是分开的工作。

## Verification

形态变更前后运行 `plumb doctor .`。修改 `AGENTS.md` 或 `plumb.toml` 后运行 `plumb affirm`（必要时 `--write`）使 `.plumb/affirmed.toml` 与二者一致。

落地前运行 `cargo fmt --all --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo check --locked --workspace --all-targets --release`、`cargo test --locked --workspace`、`ectropy .`，并证明 Guard 与 Boundary。`[windtun]` 用例 `dynet-udp` 的 `check` 有效性不等于 QA，也不证明执行或晋升。

产品测试可为其有界传输或可执行冒烟持有自己的回环监听。到达外部服务的测试显式 ignore，并在已声明主机上驱动。多产品互操作属于 Seatrial，经公开可执行文件与接口，不导入产品源。工作站自身隧道可能改写目的，外部网络结果需要独立主机证据。

`plumb doctor .` 对 `document.charter-skeleton`、`document.unstructured-whitelist`、`document.bailiwick-indexed`、`structure.seat-affirmed` 与 `unknown to the skeleton` 须为零。`DYNET_RECORD` 与网关收集器不构成完整捕获或精确客户端到流标识的证明。成对信封 cutover 须先隔离夹具演练再上生产。

## Exit

严禁在干净 `main` 集成检出上直接工作或提交；使用专用主题分支，经仓库 guard 落地。Issue 驱动的变更经其 Concord Member 交付。退出前：受影响的架构、密码、保管、锁、边界与安全不变量已回写本章程并经 `plumb affirm` 确认；工作区仅含允许范围内的预期变更且无未跟踪残留；本地提交携带有效 `Plumb-Guard-Proof` 尾注（严禁 `--no-verify`）。不把安装、签名、解密、设备报告或进程监督误称为已应用、已准入或已拆除的独立证据。
