# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""多格式导出模块 - 优化版

分工边界（与 `augmentor.export_enhanced`）
    本模块的 `Exporter` 是 pipeline / REST API / preview 的**写入层**，
    原生实现 `NATIVE_FORMATS` 那 6 种格式，其余格式委托给 `EnhancedExporter`。
    需要导出选项（打乱 / 截断 / 字段筛选）或想显式使用增强实现，用 `export_enhanced`。
    注意 `ExportFormat` 枚举由 `export_enhanced` 定义、本模块复用——**全包只有这一份**。
"""

import json
import csv
import secrets

from .atomic_write import atomic_replace
from .validation import require_sheet_safe_fieldnames, require_within_dir, sheet_text_row
import logging
from typing import List, Dict, Optional
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor, as_completed

from .converter import chatml_role, compose_user_text, sharegpt_role
from .export_enhanced import EnhancedExporter, ExportFormat, ExportOptions

logger = logging.getLogger(__name__)

# Exporter **原生实现**的格式。其余成员（json / tsv / vicuna / belle / openai /
# huggingface / raw）由 `Exporter.export` 委托给 EnhancedExporter 完成。
#
# 这个元组刻意**不等于**整个 ExportFormat：
#   * `export_all_formats` 迭代它，从而保持「一次导出 6 个文件」的既有行为。
#     若改为迭代 13 个成员的枚举，`pipeline.export_dataset(formats=None)` 与
#     CLI 的 export 命令会突然产出 13 个文件，属破坏性变更；
#   * `preview` 也以它为支持边界（预览只实现了这 6 种转换）。
NATIVE_FORMATS: tuple = (
    ExportFormat.JSONL,
    ExportFormat.LLAMA_FACTORY,
    ExportFormat.ALPACA,
    ExportFormat.SHARE_GPT,
    ExportFormat.CHATML,
    ExportFormat.CSV,
)

# 导出文件的扩展名。TSV 在枚举统一后变得可达，不能再落进 ".json" 兜底。
_FORMAT_EXTENSIONS: Dict[str, str] = {
    ExportFormat.CSV.value: ".csv",
    ExportFormat.TSV.value: ".tsv",
}


class Exporter:
    """数据导出器 - 优化版"""
    
    def __init__(self, default_format: str = "jsonl", max_workers: int = 4):
        """初始化导出器（带格式转换缓存优化）
        
        Args:
            default_format: 默认导出格式
            max_workers: 最大并发数
        """
        self.default_format = default_format
        self.max_workers = max_workers
        # 导出格式转换缓存：避免重复转换相同数据到相同格式
        self._export_cache: Dict[str, List[Dict]] = {}
        self.default_format = ExportFormat(default_format)
        self.max_workers = max_workers
    
    def _convert_to_jsonl(self, items: List[Dict]) -> List[str]:
        """转换为 JSONL 格式
        
        Args:
            items: 数据列表
        
        Returns:
            JSONL 行列表
        """
        lines = []
        for item in items:
            record = {
                "input": item.get("input", ""),
                "instruction": item.get("instruction", ""),
                "output": item.get("output", "")
            }
            lines.append(json.dumps(record, ensure_ascii=False))
        return lines
    
    def _convert_to_llama_factory(self, items: List[Dict]) -> List[Dict]:
        """转换为 Llama-Factory 格式
        
        Args:
            items: 数据列表
        
        Returns:
            Llama-Factory 格式数据列表
        """
        result = []
        for item in items:
            record = {
                "instruction": item.get("instruction", ""),
                "input": item.get("input", ""),
                "output": item.get("output", ""),
                "system": item.get("system", "你是安居乐寓的智能客服")
            }
            result.append(record)
        return result
    
    def _convert_to_alpaca(self, items: List[Dict]) -> List[Dict]:
        """转换为 Alpaca 格式
        
        Args:
            items: 数据列表
        
        Returns:
            Alpaca 格式数据列表
        """
        result = []
        for item in items:
            record = {
                "instruction": item.get("instruction", ""),
                "input": item.get("input", ""),
                "output": item.get("output", "")
            }
            result.append(record)
        return result
    
    def _convert_to_sharegpt(self, items: List[Dict]) -> List[Dict]:
        """转换为 ShareGPT 格式
        
        Args:
            items: 数据列表
        
        Returns:
            ShareGPT 格式数据列表
        """
        result = []
        for item in items:
            conversations = []
            
            # 添加历史对话
            history = item.get("history", [])
            for turn in history:
                conversations.append({
                    "from": sharegpt_role(turn.get("role", "user")),
                    "value": turn.get("content", "")
                })
            
            # 添加当前问答
            conversations.append({
                "from": "human",
                "value": compose_user_text(item)
            })
            conversations.append({
                "from": "gpt",
                "value": item.get("output", "")
            })
            
            record = {"conversations": conversations}
            result.append(record)
        return result
    
    def _convert_to_chatml(self, items: List[Dict]) -> List[Dict]:
        """转换为 ChatML 格式
        
        Args:
            items: 数据列表
        
        Returns:
            ChatML 格式数据列表
        """
        result = []
        for item in items:
            messages = []
            
            # 添加系统消息
            system = item.get("system", "你是安居乐寓的智能客服")
            if system:
                messages.append({
                    "role": "system",
                    "content": system
                })
            
            # 添加历史对话
            history = item.get("history", [])
            for turn in history:
                messages.append({
                    "role": chatml_role(turn.get("role", "user")),
                    "content": turn.get("content", "")
                })
            
            # 添加当前问答
            messages.append({
                "role": "user",
                "content": compose_user_text(item)
            })
            messages.append({
                "role": "assistant",
                "content": item.get("output", "")
            })
            
            record = {"messages": messages}
            result.append(record)
        return result
    
    def _convert_to_csv(self, items: List[Dict]) -> List[Dict]:
        """转换为 CSV 格式（返回字典列表）
        
        Args:
            items: 数据列表
        
        Returns:
            CSV 数据列表
        """
        result = []
        for item in items:
            record = {
                "instruction": item.get("instruction", ""),
                "input": item.get("input", ""),
                "output": item.get("output", "")
            }
            result.append(record)
        return result
    
    def export(self, 
               items: List[Dict], 
               output_path: str,
               format: Optional[str] = None) -> str:
        """导出数据
        
        Args:
            items: 数据列表（也接受任意可迭代对象，见 `export_stream`）
            output_path: 输出文件路径
            format: 导出格式，可传字符串（如 "jsonl"）或 `ExportFormat` 成员；
                    为 None 时使用默认格式
        
        Returns:
            实际使用的格式（字符串）
        """
        return self.export_stream(items, output_path, format)

    def export_stream(self,
                      items,
                      output_path: str,
                      format: Optional[str] = None) -> str:
        """流式导出：逐条转换、逐条写盘，内存峰值与数据集大小无关（t631）

        与 `export` 的产物**逐字节相同**，区别只在内存：改前 JSONL 先把所有行攒成
        一个 list、再 `'\\n'.join` 成整串、再编码成 bytes 交给原子写（实测 17.85MB
        数据集额外峰值 47.7MB ≈ 2.67× 文件）；JSON 数组格式也要先把整份转换结果
        物化。这里只保留「当前一条 + 一个写缓冲」。

        语义与落盘判据不变：仍写同目录临时件再原子替换，失败时目标文件保持原样。

        Args:
            items: 可迭代的数据条目（list 或生成器；生成器只会被消费一次）
            output_path: 输出文件路径
            format: 导出格式，含义同 `export`

        Returns:
            实际使用的格式（字符串）

        Raises:
            OSError: 建目录 / 写临时件 / 替换失败
            UnsupportedFormatError: 原生清单里有格式却没有分支
        """
        export_format = ExportFormat(format) if format else self.default_format

        output_path = Path(output_path)
        output_path.parent.mkdir(parents=True, exist_ok=True)

        if export_format not in NATIVE_FORMATS:
            # 没有原生实现的格式委托给 EnhancedExporter（它覆盖全部 13 种）。
            # 它们仍按整份数据工作：这是本函数管不到的那一半，见 t631 note。
            materialized = items if isinstance(items, list) else list(items)
            EnhancedExporter().export(
                materialized, str(output_path), ExportOptions(format=export_format)
            )
            logger.info(
                f"导出 {len(materialized)} 条数据到 {output_path}，格式: {export_format.value}"
            )
            return export_format.value

        # 前导点 + `.tmp-` 中段：与 atomic_write 的临时件同一命名口径，
        # 目录扫描不会把半份产物当成一份数据文件。
        tmp = output_path.with_name(
            f".{output_path.name}.tmp-{secrets.token_hex(4)}")
        count = 0
        try:
            with open(tmp, 'w', encoding='utf-8', newline='') as f:
                if export_format == ExportFormat.CSV:
                    writer = None
                    for item in items:
                        row = self._convert_to_csv([item])[0]
                        if writer is None:
                            writer = csv.DictWriter(
                                f,
                                fieldnames=require_sheet_safe_fieldnames(
                                    row.keys(), "csv"),
                            )
                            writer.writeheader()
                        writer.writerow(sheet_text_row(row))
                        count += 1
                else:
                    is_jsonl = export_format == ExportFormat.JSONL
                    if not is_jsonl:
                        f.write("[")
                    first = True
                    for item in items:
                        if not first:
                            f.write("\n" if is_jsonl else ",")
                        if is_jsonl:
                            f.write(self._convert_to_jsonl([item])[0])
                        else:
                            payload = self._convert_json_item(export_format, item)
                            # 与 atomic_write_json 的紧凑序列化逐字节一致（含严格
                            # JSON：NaN/Inf 在这里就抛，而不是写进产物）。
                            f.write(json.dumps(
                                payload, ensure_ascii=False,
                                separators=(",", ":"), allow_nan=False))
                        first = False
                        count += 1
                    if not is_jsonl:
                        f.write("]")
            atomic_replace(tmp, output_path)
        finally:
            # 替换成功后临时件已不在；失败时尽力清掉，清理错误不顶替真正的写失败。
            try:
                tmp.unlink(missing_ok=True)
            except OSError as cleanup_error:
                logger.warning(f"清理导出临时件失败 {tmp}: {cleanup_error}")

        logger.info(f"导出 {count} 条数据到 {output_path}，格式: {export_format.value}")
        return export_format.value

    def _convert_json_item(self, export_format: ExportFormat, item: Dict) -> Dict:
        """单条转换：JSON 数组族格式（t631 流式写复用同一批转换函数）"""
        if export_format == ExportFormat.LLAMA_FACTORY:
            return self._convert_to_llama_factory([item])[0]
        elif export_format == ExportFormat.ALPACA:
            return self._convert_to_alpaca([item])[0]
        elif export_format == ExportFormat.SHARE_GPT:
            return self._convert_to_sharegpt([item])[0]
        elif export_format == ExportFormat.CHATML:
            return self._convert_to_chatml([item])[0]
        else:
            # NATIVE_FORMATS 的成员在上游已经分流完毕；走到这里说明清单与分支脱节。
            from .exceptions import UnsupportedFormatError
            raise UnsupportedFormatError(
                f"{export_format} 在 NATIVE_FORMATS 里，却没有原生导出分支")

    @staticmethod
    def format_extension(format) -> str:
        """导出格式的产物扩展名（`_FORMAT_EXTENSIONS` 的唯一公开出口）"""
        value = format.value if isinstance(format, ExportFormat) else format
        return _FORMAT_EXTENSIONS.get(value, ".json")

    
    def export_all_formats(self, 
                          items: List[Dict],
                          output_dir: str,
                          base_name: str = "train_data",
                          use_parallel: bool = True) -> Dict[str, str]:
        """导出所有格式（优化版）
        
        导出的是 `NATIVE_FORMATS`（6 种），**不是**整个 `ExportFormat` 枚举——
        枚举统一后含 13 个成员，全量导出会让调用方的产物数量翻倍。
        
        Args:
            items: 数据列表
            output_dir: 输出目录
            base_name: 基础文件名
            use_parallel: 是否使用并行处理
        
        Returns:
            格式到文件路径的映射
        """
        output_dir = Path(output_dir)
        output_dir.mkdir(parents=True, exist_ok=True)
        
        results = {}
        
        def export_single(fmt):
            ext = _FORMAT_EXTENSIONS.get(fmt.value, ".json")
            output_path = require_within_dir("导出基础名", f"{base_name}_{fmt.value}{ext}", output_dir)
            self.export(items, str(output_path), fmt.value)
            return fmt.value, str(output_path)
        
        if not use_parallel:
            # 串行处理
            for fmt in NATIVE_FORMATS:
                fmt_name, path = export_single(fmt)
                results[fmt_name] = path
        else:
            # 并行处理
            with ThreadPoolExecutor(max_workers=self.max_workers) as executor:
                futures = [executor.submit(export_single, fmt) for fmt in NATIVE_FORMATS]
                
                failures = []
                for future in as_completed(futures):
                    try:
                        fmt_name, path = future.result()
                        results[fmt_name] = path
                        logger.info(f"导出格式 {fmt_name} 完成")
                    except Exception as e:
                        logger.error(f"导出失败: {e}")
                        failures.append(e)
                # A340 / L311：并行支路不再把判决咽成一片空 dict。改前是
                # 「写边拦住了、回执却看不见」——调用方拿到 `{}` 而 HTTP 面照样回
                # `success: true`（**失败冒充成功**）。改后整批 raise，失败的那一条
                # 由门口那把判据说话（写边抛的是 `DataValidationError` ⇒ 400）。
                if failures:
                    raise failures[0]
        
        return results
    
    def export_batch(self,
                     datasets: Dict[str, List[Dict]],
                     output_dir: str,
                     formats: Optional[List[str]] = None,
                     use_parallel: bool = True) -> Dict[str, Dict[str, str]]:
        """批量导出多个数据集（每个数据集可导出多种格式）

        Args:
            datasets: 数据集名称到数据列表的映射
            output_dir: 输出目录
            formats: 导出格式列表，为 None 时使用默认格式
            use_parallel: 是否使用并行处理

        Returns:
            数据集名称到 {格式: 文件路径} 的映射
        """
        output_dir_path = Path(output_dir)
        output_dir_path.mkdir(parents=True, exist_ok=True)

        # `formats=[]` 是「这几种格式一种都不导」，不是「没表态」（A343 族）：
        # 从前 `or` 把空清单套上默认格式，调用方清空勾选却仍拿到一份 jsonl。
        format_names = formats if formats is not None else [self.default_format.value]
        # 校验格式合法性，避免部分任务失败后才发现
        for fmt in format_names:
            ExportFormat(fmt)

        def export_single(name: str, items: List[Dict], fmt: str):
            ext = _FORMAT_EXTENSIONS.get(fmt, ".json")
            output_path = require_within_dir("数据集名称", f"{name}_{fmt}{ext}", output_dir_path)
            self.export(items, str(output_path), fmt)
            return name, fmt, str(output_path)

        results: Dict[str, Dict[str, str]] = {name: {} for name in datasets}

        if not use_parallel:
            for name, items in datasets.items():
                for fmt in format_names:
                    name_, fmt_, path = export_single(name, items, fmt)
                    results[name_][fmt_] = path
            return results

        with ThreadPoolExecutor(max_workers=self.max_workers) as executor:
            futures = [
                executor.submit(export_single, name, items, fmt)
                for name, items in datasets.items()
                for fmt in format_names
            ]

            failures = []
            for future in as_completed(futures):
                try:
                    name_, fmt_, path = future.result()
                    results[name_][fmt_] = path
                except Exception as e:
                    logger.error(f"批量导出失败: {e}")
                    failures.append(e)
            # A340 / L311：同上 —— 并行支路不再把判决咽掉（改前那一档回执是
            # 「一片空 dict + success: true」）。整批 raise，失败的那一条说话。
            if failures:
                raise failures[0]

        return results

    def get_supported_formats(self) -> List[str]:
        """获取支持的导出格式
        
        Returns:
            格式名称列表
        """
        return [fmt.value for fmt in ExportFormat]
