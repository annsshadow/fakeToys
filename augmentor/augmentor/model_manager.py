# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""共享模型管理器 - 单例模式"""

import logging
import os
import threading
from typing import Optional

logger = logging.getLogger(__name__)

#: 是否允许联网下载 HuggingFace 模型；默认关闭。离线环境里 huggingface_hub
#: 会对不可达请求反复退避重试（实测一次加载 >150s），而模型缺失本来就有确定性
#: 降级路径；需要首次下载时显式设 AUGMENTOR_ALLOW_MODEL_DOWNLOAD=1。
_MODEL_DOWNLOAD_ENV = "AUGMENTOR_ALLOW_MODEL_DOWNLOAD"


def model_download_allowed() -> bool:
    """当前进程是否允许联网下载 HuggingFace 模型（默认不允许）。"""
    value = os.environ.get(_MODEL_DOWNLOAD_ENV, "")
    return value.strip().lower() in {"1", "true", "yes", "on"}


class ModelManager:
    """模型管理器 - 单例模式，共享模型实例"""
    
    _instance = None
    _lock = threading.Lock()
    
    def __new__(cls):
        """单例模式"""
        if cls._instance is None:
            with cls._lock:
                if cls._instance is None:
                    cls._instance = super().__new__(cls)
                    cls._instance._initialized = False
        return cls._instance
    
    def __init__(self):
        """初始化模型管理器"""
        if self._initialized:
            return
        
        self._sentence_model = None
        self._model_lock = threading.Lock()
        self._initialized = True
    
    def get_sentence_model(self):
        """获取 sentence-transformers 模型（线程安全，带缓存复用优化）
        
        Returns:
            SentenceTransformer 模型实例或 None
        """
        if self._sentence_model is not None:
            # 模型缓存复用：直接返回已加载实例，避免重复初始化
            return self._sentence_model
        
        with self._model_lock:
            if self._sentence_model is not None:
                return self._sentence_model
            
            try:
                from sentence_transformers import SentenceTransformer
                self._sentence_model = SentenceTransformer(
                    'paraphrase-multilingual-MiniLM-L12-v2',
                    local_files_only=not model_download_allowed(),
                )
                logger.info("加载 sentence-transformers 模型成功（共享实例）")
                return self._sentence_model
            except ImportError:
                logger.warning("sentence-transformers 未安装")
                self._sentence_model = "fallback"
                return self._sentence_model
            except Exception as exc:
                # 加载失败不落哨兵会**每次调用都重试一次**：离线部署、模型缓存
                # 损坏、HuggingFace 拉取超时都会抛 OSError/HTTPError，异常直接
                # 逃逸到路由层变成 500，而 `_sentence_model` 仍是 None ——
                # 于是下一个请求（quality/dedup）再走一遍秒级的加载尝试。
                # 这里与 ImportError 同口径回退，并把原因留在日志里；
                # 进程内只付一次代价，调用方拿到的是"没有语义模型"的既有降级路径。
                logger.warning("sentence-transformers 模型加载失败，本次进程内回退：%s", exc,
                               exc_info=True)
                self._sentence_model = "fallback"
                return self._sentence_model
    
    def clear(self):
        """清空模型缓存"""
        with self._model_lock:
            self._sentence_model = None
            logger.info("清空模型缓存")


# 全局模型管理器实例
model_manager = ModelManager()
