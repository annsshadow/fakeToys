package com.faketoys.photomosaic.export

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.L3_MAX_BYTES
import com.faketoys.photomosaic.contract.L3_MAX_ENTRIES
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.media.ByteLruCache
import com.faketoys.photomosaic.media.ImageDecoderWorkCopyDecoder
import com.faketoys.photomosaic.media.WorkCopyDecodeOps
import com.faketoys.photomosaic.render.AndroidCanvasPlanRenderer
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import java.io.File
import java.io.OutputStream
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Output surface of one tier attempt. The real implementation wraps the ARGB_8888 software bitmap; tests and fake
 * environments may provide a pure-JVM double so the coordinator can be exercised without Android graphics.
 */
internal interface ExportOutput {
    val width: Int
    val height: Int

    /** Software bitmap to draw on, or null for non-Android outputs. */
    val bitmap: Bitmap?

    /** JPEG-encodes the current pixels into [out]; returns false when the encoder fails. Does not close [out]. */
    fun encodeJpeg(quality: Int, out: OutputStream): Boolean
    fun recycle()
}

internal class AndroidExportOutput(private val bmp: Bitmap) : ExportOutput {
    override val width: Int get() = bmp.width
    override val height: Int get() = bmp.height
    override val bitmap: Bitmap get() = bmp

    override fun encodeJpeg(quality: Int, out: OutputStream): Boolean =
        bmp.compress(Bitmap.CompressFormat.JPEG, quality, out)

    override fun recycle() {
        if (!bmp.isRecycled) bmp.recycle()
    }
}

internal class RenderParams(
    val plan: RenderPlan,
    val tier: ExportTier,
    val width: Int,
    val height: Int,
    val output: ExportOutput,
    val lruMaxBytes: Long = L3_MAX_BYTES,
    val lruMaxEntries: Int = L3_MAX_ENTRIES,
)

/** Validated material for one photo of the plan (READY record + existing working copy). */
internal class RenderMaterial(val photoId: String, val file: File, val width: Int, val height: Int)

internal interface ExportRenderer {
    /** Draws the plan onto [params.output] and reports the number of finished photo cells (0..cellCount). */
    suspend fun render(params: RenderParams, materials: Map<String, RenderMaterial>, onProgress: (Int) -> Unit)

    /** Drops cached decoded bitmaps and any other resources; safe to call multiple times. */
    fun release()
}

/**
 * Renders a [RenderPlan] onto the tier bitmap. Photos are decoded sequentially, one at a time, at the smallest
 * resolution that still covers their largest destination rectangle in this tier, then kept in a bounded L3 LRU
 * cache. No full-resolution source file is ever decoded here: [RenderMaterial.file] is a working copy whose short
 * edge is at most 2048 px.
 */
internal class AndroidExportRenderer(
    private val decoder: WorkCopyDecodeOps = ImageDecoderWorkCopyDecoder(),
) : ExportRenderer {

    private val lock = Any()
    private var cache: ByteLruCache<DecodeKey, Bitmap>? = null

    private data class DecodeKey(val photoId: String, val tw: Int, val th: Int)

    override suspend fun render(params: RenderParams, materials: Map<String, RenderMaterial>, onProgress: (Int) -> Unit) {
        val output = params.output
        val bitmap = output.bitmap
            ?: throw ExportFailureException(ExportErrorCode.ENCODE_FAILED, "output_unavailable")
        val width = params.width
        val height = params.height
        val lru = synchronized(lock) {
            cache ?: ByteLruCache<DecodeKey, Bitmap>(
                maxBytes = params.lruMaxBytes,
                maxEntries = params.lruMaxEntries,
                sizeOf = { _, bmp -> bmp.width.toLong() * bmp.height.toLong() * 4L },
                onEvict = { _, bmp -> if (!bmp.isRecycled) bmp.recycle() },
            ).also { cache = it }
        }
        val canvas = Canvas(bitmap)
        val planRenderer = AndroidCanvasPlanRenderer()
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        val dst = RectF()
        val src = Rect()
        var completed = 0

        for (op in params.plan.ops) {
            currentCoroutineContext().ensureActive()
            val fill = op.fillArgb
            if (fill != null) {
                planRenderer.drawFill(canvas, op, width, height)
                continue
            }
            val photoId = op.photoId
                ?: throw ExportFailureException(ExportErrorCode.INVALID_REQUEST, "op_missing_content")
            val crop = op.srcCrop
                ?: throw ExportFailureException(ExportErrorCode.INVALID_REQUEST, "op_crop_missing")
            val cropW = crop.right - crop.left
            val cropH = crop.bottom - crop.top
            if (cropW <= 0f || cropH <= 0f || crop.left < 0f || crop.top < 0f || crop.right > 1f || crop.bottom > 1f) {
                throw ExportFailureException(ExportErrorCode.INVALID_REQUEST, "op_crop_invalid")
            }
            val material = materials[photoId]
                ?: throw ExportFailureException(ExportErrorCode.MATERIAL_UNAVAILABLE, "material_missing", listOf(photoId))
            if (material.width <= 0 || material.height <= 0) {
                throw ExportFailureException(ExportErrorCode.MATERIAL_UNAVAILABLE, "material_invalid", listOf(photoId))
            }
            dst.set(
                op.dst.left * width,
                op.dst.top * height,
                op.dst.right * width,
                op.dst.bottom * height,
            )

            // Smallest decode target that still covers the destination rectangle for this crop window.
            val targetW = min(material.width, max(1, ceil(dst.width() / cropW).toInt()))
            val targetH = min(material.height, max(1, ceil(dst.height() / cropH).toInt()))
            val key = DecodeKey(photoId, targetW, targetH)

            var transient: Bitmap? = null
            val cached = lru.get(key)
            val decoded: Bitmap
            if (cached != null && !cached.isRecycled) {
                decoded = cached
            } else {
                val fresh = try {
                    decoder.decodeSoftwareExact(material.file, targetW, targetH)
                } catch (ce: CancellationException) {
                    throw ce
                } catch (oom: OutOfMemoryError) {
                    throw oom
                } catch (t: Throwable) {
                    throw ExportFailureException(ExportErrorCode.MATERIAL_UNAVAILABLE, "decode_failed", listOf(photoId), t)
                }
                if (lru.put(key, fresh)) {
                    decoded = fresh
                } else {
                    // Larger than the whole cache budget: usable once, then released right after the draw.
                    decoded = fresh
                    transient = fresh
                }
            }

            val dw = decoded.width
            val dh = decoded.height
            val sl = (crop.left * dw).roundToInt().coerceIn(0, dw - 1)
            val st = (crop.top * dh).roundToInt().coerceIn(0, dh - 1)
            val sr = (crop.right * dw).roundToInt().coerceIn(sl + 1, dw)
            val sb = (crop.bottom * dh).roundToInt().coerceIn(st + 1, dh)
            src.set(sl, st, sr, sb)
            canvas.drawBitmap(decoded, src, dst, paint)
            transient?.let { if (!it.isRecycled) it.recycle() }

            completed++
            onProgress(completed)
        }

        if (completed != params.plan.cellCount) {
            throw ExportFailureException(ExportErrorCode.INVALID_REQUEST, "cell_count_mismatch")
        }
    }

    override fun release() {
        val old = synchronized(lock) {
            val c = cache
            cache = null
            c
        }
        old?.clear()
    }
}
