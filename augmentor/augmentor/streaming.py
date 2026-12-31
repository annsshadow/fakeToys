# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""流式处理模块

提供大数据集的流式处理能力，支持分块读取、处理和写入。
"""

import json
import logging
import os
import secrets
from typing import List, Dict, Iterator, Callable, Optional, Generator, Any
from pathlib import Path
from dataclasses import dataclass
from .atomic_write import atomic_replace
from .exceptions import StreamError, DataFormatError, DataValidationError
from .validation import require_count, require_choice

#: L199（B265）：`StreamWriter` 两个字符串形参的封闭清单（A77 单一权威）。
#: 改前两者各只与一个字面量比一次：`format` 只跟 'jsonl' 比 ⇒ `"csv"` / `"JSONL"`
#: 静默落 json 支，**把 JSON 数组写进用户声称为 csv 的产物**；`mode` 只跟 'w' 比
#: ⇒ `mode='a' + format='json'` 时三处方括号记账被静默跳过，追加写出无括号的
#: 半份 JSON。两者都是「声明与产物不一致」且全程无信号。
WRITER_MODES = ("w", "a")
WRITER_FORMATS = ("json", "jsonl")

try:
    from .memory_monitor import MemoryMonitor
    HAS_MEMORY_MONITOR = True
except ImportError:
    HAS_MEMORY_MONITOR = False

logger = logging.getLogger(__name__)

_WS = " \t\r\n"
_DEFAULT_READ_SIZE = 65536


def _next_retry_gap(gap: int) -> int:
    """重试解码之前要求缓冲至少新增的字符数：逐次翻倍

    一次失败的 `raw_decode` 会把整段缓冲从头扫到尾（C 扫描器不能续扫），按固定
    `read_size` 重试 ⇒ 单个跨块元素 O(n²)；让增量本身几何增长 ⇒ 重扫总量回到线性，
    峰值内存不变（一只元素本来就要整只待在缓冲里）。本函数也是测试缝：换成恒等
    即退回旧节奏，`tests/unit/test_stream_retry_backoff_l294.py` 用它做牙齿臂。
    """
    return gap * 2


def _peek_first_non_space(stream, read_size: int = 4096) -> Optional[str]:
    """返回流中第一个非空白字符

    .. note::
       本函数会**消费**流内容，调用方需自行 `seek(0)` 复位。

    Args:
        stream: 已打开的文本流
        read_size: 每次读取的字符数

    Returns:
        第一个非空白字符；流为空时返回 None
    """
    while True:
        chunk = stream.read(read_size)
        if not chunk:
            return None
        for ch in chunk:
            if ch not in _WS:
                return ch


def _iter_json_array_items(stream, read_size: int = _DEFAULT_READ_SIZE,
                           strict: bool = False) -> Iterator[Any]:
    """增量解析 JSON 数组 `[...]`，逐条产出元素

    这是本模块「真流式」的核心：任何时刻内存里只有约一个 `read_size` 的缓冲
    加上当前元素，**不会把整个数组载入内存**。原实现用 `f.read()` + `json.loads`
    先整体载入再切片，10GB 的数组必然 OOM。

    元素边界交给 `json.JSONDecoder.raw_decode` 判定，因此字符串与嵌套结构内的
    逗号/括号不会被误当成分隔符。

    Args:
        stream: 已打开并定位到数组起始处的文本流
        read_size: 每次从流中读取的字符数
        strict: 严格模式（t631）。默认 False 保持既有「尽力而为」语义：数组未闭合
            （文件被截断）、尾随逗号、`]` 之后的多余内容都被容忍。True 时三者都抛
            `DataFormatError`，与 `json.load` 的判据对齐——导出路径用它，因为
            「读到一半的文件」不能被当成一份完整数据集静默导出。

    Yields:
        数组中的每个元素

    Raises:
        DataFormatError: 内容不是合法 JSON 数组（如元素间缺少逗号、非法 JSON）；
            strict 模式下另有数组未闭合 / 尾随逗号 / 结束后还有多余内容
    """
    decoder = json.JSONDecoder()
    buf = ""
    pos = 0
    eof = False

    def fill() -> None:
        nonlocal buf, eof
        chunk = stream.read(read_size)
        if chunk:
            buf += chunk
        else:
            eof = True

    def compact() -> None:
        nonlocal buf, pos
        if pos:
            buf = buf[pos:]
            pos = 0

    def skip_ws() -> bool:
        """跳过空白（必要时补充缓冲）；返回是否仍有内容可读"""
        nonlocal buf, pos
        while True:
            while pos < len(buf) and buf[pos] in _WS:
                pos += 1
            if pos < len(buf):
                return True
            if eof:
                return False
            compact()
            fill()

    if not skip_ws() or buf[pos] != "[":
        raise DataFormatError("流式数组读取要求文件以 '[' 开头")

    pos += 1
    first = True

    while True:
        if not skip_ws():
            if strict:
                raise DataFormatError("JSON 数组未闭合（文件在数组结束前结束）")
            return  # 数组未闭合（文件被截断）：按已读到的元素结束
        if buf[pos] == "]":
            if strict:
                # `]` 之后只允许空白：json.load 对多余内容报 Extra data，
                # 这里同一判据，避免把「数组 + 垃圾」当成完整数据集。
                if buf[pos + 1:].strip():
                    raise DataFormatError("JSON 数组结束后还有多余内容")
                while True:
                    chunk = stream.read(read_size)
                    if not chunk:
                        break
                    if chunk.strip():
                        raise DataFormatError("JSON 数组结束后还有多余内容")
            return
        if not first:
            if buf[pos] != ",":
                raise DataFormatError(
                    f"JSON 数组元素之间缺少逗号，实际遇到 {buf[pos]!r}"
                )
            pos += 1
            if not skip_ws():
                raise DataFormatError("JSON 数组在逗号之后意外结束")
            if buf[pos] == "]":
                if strict:
                    raise DataFormatError("JSON 数组不允许尾随逗号")
                return  # 容忍尾随逗号

        gap = read_size
        while True:
            try:
                value, end = decoder.raw_decode(buf, pos)
            except json.JSONDecodeError:
                if eof:
                    raise
                # 攒够「上次失败点之后再新增 gap 个字符」才重试：失败一次就是整段缓冲被从头
                # 重扫一遍，增量逐次翻倍 ⇒ 重扫总量从 O(n²) 回到 O(n)
                target = len(buf) + gap
                while not eof and len(buf) < target:
                    fill()
                gap = _next_retry_gap(gap)
                continue

            # 数值可能跨缓冲边界：raw_decode 会把已构成合法数字的前缀（如 "1"）先交出来。
            # 若数字后面紧跟数字、小数点、指数符号或正负号，或缓冲正好在数字末尾截断，
            # 就不能 yield，必须补读并从原起点重新解析（t661）。
            if isinstance(value, (int, float)) and not isinstance(value, bool):
                incomplete = end == len(buf) and not eof
                # 逐字符拆开写：避免手写含两个以上表格前导的字符集（l287 单权威）
                if end < len(buf) and (buf[end] in "0123456789.eE+" or buf[end] == "-"):
                    if eof:
                        raise DataFormatError(
                            f"JSON 数组元素之间缺少逗号，实际遇到 {buf[end]!r}"
                        )
                    incomplete = True
                if incomplete:
                    target = len(buf) + gap
                    while not eof and len(buf) < target:
                        fill()
                    gap = _next_retry_gap(gap)
                    continue
            break

        yield value
        pos = end
        first = False
        compact()


def _chunked(items: Iterator[Any], size: int) -> Iterator[List[Any]]:
    """把迭代器按 size 切分为列表块"""
    chunk: List[Any] = []
    for item in items:
        chunk.append(item)
        if len(chunk) >= size:
            yield chunk
            chunk = []
    if chunk:
        yield chunk


def _is_single_json_value(stream, read_size: int = _DEFAULT_READ_SIZE) -> bool:
    """判断整个流是否为「单个 JSON 值」（例如 `{"a": 1}`）

    用于保持 `_count_items` 的既有语义：单个 JSON 值计 0 条。
    对 JSONL 文件会在读到第二个值后立刻返回 False，代价很低。

    .. note::
       本函数会消费流内容，调用方需自行 `seek(0)` 复位。

    Args:
        stream: 已打开的文本流
        read_size: 每次读取的字符数

    Returns:
        整个流是否恰好包含一个 JSON 值
    """
    decoder = json.JSONDecoder()
    buf = ""
    pos = 0
    eof = False

    while True:
        while pos < len(buf) and buf[pos] in _WS:
            pos += 1
        if pos < len(buf):
            break
        if eof:
            return False
        more = stream.read(read_size)
        if not more:
            eof = True
        else:
            buf += more

    gap = read_size
    while True:
        try:
            _, end = decoder.raw_decode(buf, pos)
            break
        except json.JSONDecodeError:
            if eof:
                return False
            # 与 `_iter_json_array_items` 同一族：攒够一块几何增量再重试，避免整段缓冲反复重扫
            target = len(buf) + gap
            while not eof and len(buf) < target:
                more = stream.read(read_size)
                if not more:
                    eof = True
                else:
                    buf += more
            gap = _next_retry_gap(gap)

    pos = end
    while True:
        while pos < len(buf) and buf[pos] in _WS:
            pos += 1
        if pos < len(buf):
            return False  # 首个值之后仍有内容 → 不是单个值
        if eof:
            return True
        more = stream.read(read_size)
        if not more:
            eof = True
        else:
            buf += more


@dataclass
class StreamConfig:
    """流式处理配置"""
    chunk_size: int = 1000  # 每次处理的数据条数
    buffer_size: int = 10000  # 写入缓冲区大小
    max_memory_mb: int = 512  # 最大内存使用（MB）

    def __post_init__(self):
        """取值判据（A46② / L156）：三个计数键取正。

        改前三键零反馈：`StreamReader` 的 `chunk_size` 形参早在 L51 起就按
        `require_count(minimum=1)` 判负，配置类这边却是全盲——同一档的下界住两处
        （A77 形状），且 `StreamConfig(chunk_size=0)` 静默构造成功。本轮把配置侧
        接到同一档（`1` 是调用点字面量，无既有常数可共引，数值相等由守卫钉死）。
        本类今天没有产品消费方（A46② 留档口径），判据买「写时就报」不买房子；
        `buffer_size` / `max_memory_mb` 无消费侧权威，下界 1 按「正数量」读法。
        """
        require_count('streaming.chunk_size', self.chunk_size, minimum=1)
        require_count('streaming.buffer_size', self.buffer_size, minimum=1)
        require_count('streaming.max_memory_mb', self.max_memory_mb, minimum=1)


class StreamReader:
    """数据流读取器
    
    支持分块读取JSON文件，避免一次性加载全部数据到内存。
    """
    
    def __init__(self, file_path: str, chunk_size: int = 1000):
        """初始化读取器
        
        Args:
            file_path: 文件路径
            chunk_size: 每次读取的数据条数，不小于 1 的整数
                （步长没有「每块 0 条」的合法读法，判据见 `require_count`）
        """
        require_count("chunk_size", chunk_size, minimum=1)
        self.file_path = Path(file_path)
        self.chunk_size = chunk_size
        self._total_count: Optional[int] = None
    
    def _count_items(self) -> int:
        """统计文件中的数据条数（流式，不整体载入内存）

        这是「条数」这条规则的**唯一权威**：`read_chunks` 边读边数时用的是同一套分支
        （数组数元素、单个 JSON 值计 0、其余数非空行），两条路径的读数由
        `tests/unit/test_stream_single_pass_l86.py` 逐形状对账。

        Returns:
            数据条数
        """
        if self._total_count is not None:
            return self._total_count

        with open(self.file_path, 'r', encoding='utf-8') as f:
            first = _peek_first_non_space(f)
            f.seek(0)

            if first == "[":
                # JSON 数组：增量解析计数（原实现会先 f.read() 整个文件）
                count = sum(1 for _ in _iter_json_array_items(f))
            elif first is None:
                count = 0
            elif _is_single_json_value(f):
                # 整个文件是单个 JSON 值（如 {"a": 1}）：保持既有语义，计 0 条
                count = 0
            else:
                # JSONL：逐行统计非空行
                f.seek(0)
                count = sum(1 for line in f if line.strip())

        self._total_count = count
        return count

    def read_chunks(self) -> Generator[List[Dict], None, None]:
        """分块读取数据（真流式：内存占用与文件大小无关）

        原实现先 `f.read()` 整个文件再 `json.loads`，最后才切片——名为流式，
        实际峰值内存等于整个数据集。现在数组走增量解析，JSONL 走逐行读取。

        这一趟**同时**按 `_count_items` 的同一套规则把条数记进 `_total_count`，
        所以完整读完之后 `total_count` 零 I/O 可取（A145：以前为拿这个整数要把整份
        输入多解析一遍）。中途弃读则不写缓存，下次取数仍回落到 `_count_items`。

        Yields:
            数据块列表
        """
        with open(self.file_path, 'r', encoding='utf-8') as f:
            first = _peek_first_non_space(f)
            f.seek(0)

            if first == "[":
                # JSON 数组格式：增量解析，逐块产出；条数 = 产出的元素数，
                # 与 `_count_items` 的 `sum(1 for _ in _iter_json_array_items(f))` 同源
                count = 0
                for chunk in _chunked(_iter_json_array_items(f), self.chunk_size):
                    count += len(chunk)
                    yield chunk
                self._total_count = count
                return

            if first is not None and _is_single_json_value(f):
                # 整个文件是单个 JSON 值：计 0 条（与 `_count_items` 同一条语义）。
                # 下面的逐行读不改，所以单行合法对象仍会被产出一条——那是既有的
                # 「计数面 0、处理面 1」分叉，本轮只搬 I/O，不动它（另立 A147 记下）。
                self._total_count = 0
            else:
                self._total_count = None
            f.seek(0)

            # JSONL 格式：逐行流式读取，跳过无效行
            chunk: List[Dict] = []
            raw_lines = 0
            for line in f:
                line = line.strip()
                if not line:
                    continue
                raw_lines += 1
                try:
                    item = json.loads(line)
                except json.JSONDecodeError:
                    logger.warning(f"跳过无效行: {line[:100]}")
                    continue
                chunk.append(item)
                if len(chunk) >= self.chunk_size:
                    yield chunk
                    chunk = []

            if chunk:
                yield chunk

            if self._total_count is None:
                self._total_count = raw_lines
    
    def read_all(self) -> List[Dict]:
        """读取全部数据（仅适用于小数据集）

        与 `read_chunks` 共用容器识别与逐行读逻辑：小文件若是多行 JSONL，
        直接 `json.load` 会报 Extra data，单行对象又会违背 `List[Dict]` 的
        返回约定（t662）。
        
        Returns:
            数据列表
        """
        return [item for chunk in self.read_chunks() for item in chunk]
    
    @property
    def total_count(self) -> int:
        """获取数据总数"""
        return self._count_items()


class StreamProcessor:
    """数据流处理器
    
    支持对数据进行流式处理，边读取边处理边写入。
    """
    
    def __init__(self, 
                 reader: StreamReader,
                 processor: Callable[[List[Dict]], List[Dict]],
                 writer: Optional['StreamWriter'] = None):
        """初始化处理器
        
        Args:
            reader: 数据读取器
            processor: 处理函数，接收数据块，返回处理后的数据块
            writer: 数据写入器，为 None 时不写入
        """
        self.reader = reader
        self.processor = processor
        self.writer = writer
        self._processed_count = 0
        # 以前这里在构造期就取 `reader.total_count`，而那个整数只服务于进度日志与报告，
        # 代价是把整份输入多解析一遍（A145）。条数改由 `process()` 这一趟顺路产出。
        self._total_count: Optional[int] = None
    
    def process(self) -> Dict:
        """执行流式处理

        Returns:
            处理报告

        .. note::
           **单值文件的 total_input / processed 分叉（A147，L182 记档钉死）**：一份只写单个
           JSON 值（如一行 ``{"a": 1}``，非 JSON 数组）的文件，``_count_items`` 走
           「单个 JSON 值」支计 **0 条**（它数的是数据项、单值不是数据项），而 ``read_chunks``
           的逐行循环把它 ``json.loads`` 成功并产出 1 条 ⇒ 本报告对这种文件读作
           ``total_input=0`` 而 ``processed=1``。这是既有契约（L86 逐形状钉住 0/1 两格），
           本轮**不**改读数（改 0→1 会动 API/CLI 报告文案与既有断言，属对外变更，留给单独轮）——
           在此把分叉写明，读者看到 total_input 与 processed 不一致时不必当 bug。
        """
        self._processed_count = 0
        # 只累计计数，不保留结果本身——原实现用 results.extend() 把全部输出
        # 留在内存里，与其自身「不累积全部结果到内存」的注释相矛盾，
        # 大数据集下等于把内存问题从读取端搬到了处理端。
        total_output = 0
        memory_monitor = MemoryMonitor(interval_mb=512) if HAS_MEMORY_MONITOR else None
        
        for chunk in self.reader.read_chunks():
            # 调用处理器前记下本块接收的条数：处理器可能原地 pop 过滤，
            # 返回后再读 len(chunk) 会把「已处理」少报成剩余条数（t664）。
            input_len = len(chunk)
            processed_chunk = self.processor(chunk)
            
            # 内存优化：直接写入而非全部累积到内存
            if self.writer:
                self.writer.write_chunk(processed_chunk)
            
            total_output += len(processed_chunk)
            
            # 内存监控检查（集成优化）
            if memory_monitor is not None and input_len > 100:
                memory_monitor.take_snapshot()
            
            self._processed_count += input_len
            logger.info(f"已处理 {self._processed_count} 条")

        # 完整读完这一趟之后条数已在读取器的缓存里，取用零 I/O（A145）。
        # 进度日志因此改为「边跑边报已处理数、跑完再报总数」：以前那条
        # 「已处理 x/总数」的分母是构造期多付一整趟解析换来的。
        self._total_count = self.reader.total_count
        logger.info(f"流式处理完成：输入 {self._total_count} 条，已处理 {self._processed_count} 条")
        
        # 最终内存状态记录
        if memory_monitor is not None:
            memory_summary = memory_monitor.get_trend()
            logger.info(f"流式处理内存监控完成，峰值: {memory_monitor.get_peak_usage_mb():.2f} MB，趋势: {memory_summary}")
        
        return {
            "total_input": self._total_count,
            "total_output": total_output,
            "processed": self._processed_count
        }


class StreamWriter:
    """数据流写入器
    
    支持分块写入数据到文件。
    """
    
    def __init__(self, 
                 file_path: str,
                 mode: str = 'w',
                 format: str = 'json'):
        """初始化写入器
        
        Args:
            file_path: 文件路径
            mode: 文件模式 ('w' 写入, 'a' 追加)
            format: 输出格式 ('json' 或 'jsonl')

        Raises:
            DataValidationError: `mode` / `format` 不在各自封闭清单内
        """
        for knob, value, choices in (("mode", mode, WRITER_MODES),
                                     ("format", format, WRITER_FORMATS)):
            if value is None:
                raise DataValidationError(
                    f"{knob} 不能为 null，合法取值: {' / '.join(choices)}"
                )
            require_choice(knob, value, choices=choices)

        # L208（B266②）：追加一份**已闭合**的 JSON 数组，任何写法都产不出合法
        # JSON。实测（Temp l208_probe.py）：第一次 w 写出 '[{"a": 1}]'（合法、
        # 已闭合），第二次 a 把 '{"b": 2}' 接在后面 ⇒ '[{"a": 1}]{"b": 2}'，
        # json.loads 报 "Extra data"。候选②（读回原数组、追加后整体重写）是
        # O(n) 读 + O(n) 写，违背「流式写入器」的初衷，故不做。多批数据进同一个
        # 文件的正确做法是：一次性写，或用 format='jsonl'（它天生可追加）。
        if format == "json" and mode == "a":
            raise DataValidationError(
                "mode='a' 不能与 format='json' 组合：追加一份已闭合的 "
                "JSON 数组只会产出非法 JSON（实测 '[{\"a\": 1}]{\"b\": 2}'）。"
                "要多批写入同一文件，请一次性写，或改用 format='jsonl'"
            )

        self.file_path = Path(file_path)
        self.mode = mode
        self.format = format
        self._file = None
        self._first_chunk = True
        self._needs_newline = False
        # L202：整批写完才清；中途抛出就一直保持 True，close()/__exit__ 据此
        # 不补闭合括号，避免把写崩的产物伪装成合法 JSON。
        self._failed = False
    
    def __enter__(self):
        if self._file is not None:
            raise StreamError("写入器已打开，不能嵌套进入同一会话")
        # 每次重新打开都是全新写入会话：重置分隔符与失败状态（t659）
        self._first_chunk = True
        self._failed = False
        self._needs_newline = False
        if self.mode == "a" and self.format == "jsonl" and self.file_path.exists():
            # 追加前只探查现有文件末尾一个字节：末行无换行时先补一个，
            # 避免把两条 JSONL 拼到同一行（t660）；空文件不补。
            with open(self.file_path, "rb") as probe:
                probe.seek(0, os.SEEK_END)
                if probe.tell() > 0:
                    probe.seek(-1, os.SEEK_END)
                    self._needs_newline = probe.read(1) not in (b"\n", b"\r")
        self._file = open(self.file_path, self.mode, encoding='utf-8')
        if self.format == 'json' and self.mode == 'w':
            self._file.write('[')
        return self
    
    def __exit__(self, exc_type, exc_val, exc_tb):
        if self._file:
            # L201（B266）：异常穿过 with 块时**不补**闭合括号。
            # 改前无条件补 ']'，而 write_chunk 是「先写分隔符再序列化」，序列化一炸
            # 盘上就留下悬挂逗号 ⇒ 最终产物 '[{"a": 1},]'，一份非法 JSON
            # （实测 json.loads 报 Illegal trailing comma）。用户先看到 TypeError，
            # 回头看文件还以为「写到一半了」，其实是永久损坏。
            # 不补则盘上是明确的截断形态，且调用方本来就要处理正在传播的那个异常。
            if (exc_type is None and not self._failed
                    and self.format == 'json' and self.mode == 'w'):
                self._file.write(']')
            self._file.close()
            self._file = None
    
    def write_chunk(self, chunk: List[Dict]):
        """写入数据块
        
        Args:
            chunk: 数据块列表
        """
        if not self._file:
            raise StreamError("写入器未打开")
        if self._failed:
            # 本会话已经失败过：拒绝继续写出并保留失败标记，不能让后续成功块
            # 把缺记录的产物伪装成完整 JSON（t663）
            return
        
        self._failed = True
        try:
            for item in chunk:
                if self.format == 'jsonl':
                    if self._needs_newline:
                        self._file.write('\n')
                        self._needs_newline = False
                    line = json.dumps(item, ensure_ascii=False)
                    self._file.write(line + '\n')
                else:  # json
                    # L201（B266）：先序列化再写分隔符。改前顺序相反，json.dumps 抛异常时
                    # 上一个 ',' 已经落盘 ⇒ 留下悬挂逗号（与 __exit__ 那条合起来才构成
                    # 完整的非法 JSON）。分开任何一半都还会坏，所以两处必须一起改。
                    payload = json.dumps(item, ensure_ascii=False)
                    if not self._first_chunk:
                        self._file.write(',')
                    self._file.write(payload)
                    self._first_chunk = False
            self._file.flush()
        except Exception:
            self._failed = True
            raise
        self._failed = False
    
    def close(self):
        """关闭写入器"""
        if self._file:
            if self.format == 'json' and self.mode == 'w' and not self._failed:
                self._file.write(']')
            self._file.close()
            self._file = None


class StreamAugmentor:
    """流式增强器
    
    结合读取器、处理器和写入器的高级接口。
    """
    
    def __init__(self, 
                 input_file: str,
                 output_file: str,
                 processor: Callable[[List[Dict]], List[Dict]],
                 chunk_size: int = 1000,
                 output_format: str = 'jsonl'):
        """初始化流式增强器
        
        Args:
            input_file: 输入文件路径
            output_file: 输出文件路径
            processor: 处理函数
            chunk_size: 分块大小
            output_format: 输出格式
        """
        # 就地流式是数据破坏：写入器以 'w' 打开输出，会在读第一块之前截断输入。
        # 直接拒绝（400），而不是让「处理成功、文件变空」看起来没问题。
        if Path(input_file).resolve() == Path(output_file).resolve():
            raise DataValidationError("就地流式处理会先截断输入文件；请给不同的 output_file")
        Path(output_file).parent.mkdir(parents=True, exist_ok=True)
        self.reader = StreamReader(input_file, chunk_size)
        self.writer = StreamWriter(output_file, format=output_format)
        self.processor = StreamProcessor(self.reader, processor, self.writer)
    
    def augment(self) -> Dict:
        """执行流式增强
        
        Returns:
            处理报告
        """
        target = self.writer.file_path
        if not target.exists():
            # 没有旧产物可保护：直接写，避免无谓的临时件 I/O
            with self.writer:
                return self.processor.process()
        # 已有旧产物：写同目录临时件，完整成功后原子替换。输入不存在、首块
        # 读取失败或处理中途抛错时旧产物逐字节保留（t658）。
        tmp = target.with_name(f".{target.name}.tmp-{secrets.token_hex(4)}")
        try:
            self.writer.file_path = tmp
            try:
                with self.writer:
                    report = self.processor.process()
            finally:
                self.writer.file_path = target
            atomic_replace(tmp, target)
            return report
        finally:
            # 不先 exists 再 unlink（l281 判过存在再动手）：竞态下直接吞掉缺失
            try:
                tmp.unlink()
            except FileNotFoundError:
                pass


def create_stream_processor(processor_func: Callable) -> Callable:
    """创建流式处理器工厂（A46① 收口，L152，B222）

    Args:
        processor_func: 单条数据处理函数

    Returns:
        流式处理函数

    原签名的 `chunk_size` 形参从未被读（工厂闭包逐条处理、无状态，
    块边界无任何可观测后果）——「设了没生效」的死形参，按 A46 记档口径删除。
    """
    def stream_process(items: List[Dict]) -> List[Dict]:
        results = []
        for item in items:
            try:
                result = processor_func(item)
                if result is not None:
                    results.append(result)
            except Exception as e:
                logger.warning(f"处理数据失败: {e}")
        return results
    
    return stream_process
