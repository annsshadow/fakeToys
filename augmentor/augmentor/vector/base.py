# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""向量数据库抽象接口"""

import logging
from abc import ABC, abstractmethod
from typing import List, Dict, Optional, Any

import numpy as np
from ..exceptions import VectorError

logger = logging.getLogger(__name__)


def normalize_vectors(vectors: np.ndarray) -> np.ndarray:
    """对向量做 L2 归一化

    Args:
        vectors: 向量矩阵 (n, d)

    Returns:
        归一化后的向量矩阵
    """
    vectors = np.asarray(vectors, dtype=np.float32)
    if vectors.ndim == 1:
        vectors = vectors.reshape(1, -1)

    norms = np.linalg.norm(vectors, axis=1, keepdims=True)
    norms[norms == 0] = 1.0
    return vectors / norms


class VectorDB(ABC):
    """向量数据库抽象基类"""

    def __init__(self, dimension: int = 384, collection: str = "default"):
        """初始化向量数据库

        Args:
            dimension: 向量维度
            collection: 集合名称
        """
        if dimension <= 0:
            raise VectorError("向量维度必须为正整数")

        self.dimension = dimension
        self.collection = collection
        self._ids: List[str] = []
        self._metadata: List[Dict] = []

    def _validate_vectors(self, vectors: List[np.ndarray]):
        """校验向量列表

        Args:
            vectors: 向量列表

        Raises:
            VectorError: 向量维度不匹配
        """
        for vector in vectors:
            array = np.asarray(vector)
            if array.ndim != 1 or array.shape[0] != self.dimension:
                raise VectorError(
                    f"向量维度不匹配: 期望 {self.dimension}，实际 {array.shape}"
                )

    def _validate_lengths(self, vectors: List[np.ndarray], metadata: List[Dict]):
        """校验向量与元数据长度一致

        Args:
            vectors: 向量列表
            metadata: 元数据列表

        Raises:
            VectorError: 长度不一致
        """
        if len(vectors) != len(metadata):
            raise VectorError("vectors 与 metadata 长度不一致")

    def _existing_ids_for_generation(self) -> set:
        """返回已占用的 ID 全集（子类可覆写以纳入底层集合里已有的 ID）"""
        return set(self._ids)

    def _generate_ids(self, count: int, start: Optional[int] = None) -> List[str]:
        """生成未占用的自增 ID

        记录数不能代表尚未用过的编号：删除中间记录后剩余 ID 不再连续，
        用 `len(self._ids)` 当下一个编号会撞上已有 ID。这里从起点逐个
        跳过已占用的编号，保证省略 ids 的追加总能拿到空闲编号。

        Args:
            count: 数量
            start: 起始序号，为 None 时从 0 起找空位

        Returns:
            ID 列表
        """
        used = self._existing_ids_for_generation()
        candidate = 0 if start is None else start
        ids: List[str] = []
        while len(ids) < count:
            vid = f"{self.collection}-{candidate}"
            candidate += 1
            if vid in used:
                continue
            used.add(vid)
            ids.append(vid)
        return ids

    @abstractmethod
    def add_vectors(self,
                    vectors: List[np.ndarray],
                    metadata: List[Dict],
                    ids: Optional[List[str]] = None) -> List[str]:
        """添加向量

        Args:
            vectors: 向量列表
            metadata: 元数据列表
            ids: 可选的 ID 列表

        Returns:
            写入的 ID 列表
        """
        raise NotImplementedError

    @abstractmethod
    def search(self, query: np.ndarray, top_k: int = 5) -> List[Dict[str, Any]]:
        """检索相似向量

        Args:
            query: 查询向量
            top_k: 返回条数，不小于 0 的整数（各后端在入口判，见 `require_count`）

        Returns:
            结果列表 [{"id":..., "score":..., "metadata":...}]
        """
        raise NotImplementedError

    @abstractmethod
    def delete(self, ids: List[str]) -> int:
        """删除向量

        Args:
            ids: 待删除的 ID 列表

        Returns:
            实际删除数量
        """
        raise NotImplementedError

    def count(self) -> int:
        """获取向量数量

        Returns:
            向量数量
        """
        return len(self._ids)

    def clear(self):
        """清空数据库"""
        self._ids = []
        self._metadata = []

    def get_metadata(self, vector_id: str) -> Optional[Dict]:
        """按 ID 获取元数据

        Args:
            vector_id: 向量 ID

        Returns:
            元数据字典，不存在时返回 None
        """
        if vector_id in self._ids:
            return self._metadata[self._ids.index(vector_id)]
        return None
