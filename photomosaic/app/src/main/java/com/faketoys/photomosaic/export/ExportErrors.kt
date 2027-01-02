package com.faketoys.photomosaic.export

import com.faketoys.photomosaic.contract.ExportErrorCode
import java.util.Locale

/** Internal failure carrying a contract [ExportErrorCode] and short technical detail codes only (no paths/URIs). */
internal class ExportFailureException(
    val code: ExportErrorCode,
    val detail: String? = null,
    val affectedPhotoIds: List<String> = emptyList(),
    cause: Throwable? = null,
) : Exception(detail ?: code.name, cause)

/** Best-effort classification of IO failures (ENOSPC detection) into contract error codes. */
internal object IoFailures {

    fun isStorageFull(t: Throwable): Boolean {
        var current: Throwable? = t
        var depth = 0
        while (current != null && depth < 8) {
            val message = current.message?.lowercase(Locale.ROOT).orEmpty()
            if (message.contains("enospc") ||
                message.contains("no space left") ||
                message.contains("disk full") ||
                message.contains("insufficient storage") ||
                message.contains("not enough space") ||
                message.contains("no space")
            ) {
                return true
            }
            if (current.javaClass.name.contains("ErrnoException") && message.contains("28")) return true
            current = current.cause
            depth++
        }
        return false
    }

    /** ENOSPC-like IO failures map to STORAGE_FULL; everything else keeps [fallback] with a short [detail]. */
    fun classify(t: Throwable, fallback: ExportErrorCode, detail: String): ExportFailureException =
        if (isStorageFull(t)) {
            ExportFailureException(ExportErrorCode.STORAGE_FULL, "storage_full", cause = t)
        } else {
            ExportFailureException(fallback, detail, cause = t)
        }
}
