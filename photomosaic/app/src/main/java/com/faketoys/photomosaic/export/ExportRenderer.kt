package com.faketoys.photomosaic.export

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import com.faketoys.photomosaic.contract.ColorGrade
import com.faketoys.photomosaic.contract.DrawOp
import com.faketoys.photomosaic.contract.EXPORT_JPEG_QUALITY
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportImageFormat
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

    /**
     * PNG-encodes the current pixels into [out] losslessly; returns false when the encoder fails. Does not close
     * [out]. The default keeps legacy JVM doubles compiling; it is only exercised by PNG requests.
     */
    fun encodePng(out: OutputStream): Boolean = encodeJpeg(EXPORT_JPEG_QUALITY, out)

    /** Encodes with the requested format and (for JPEG) quality. */
    fun encode(format: ExportImageFormat, quality: Int, out: OutputStream): Boolean = when (format) {
        ExportImageFormat.JPEG -> encodeJpeg(quality, out)
        ExportImageFormat.PNG -> encodePng(out)
    }

    fun recycle()
}

internal class AndroidExportOutput(private val bmp: Bitmap) : ExportOutput {
    override val width: Int get() = bmp.width
    override val height: Int get() = bmp.height
    override val bitmap: Bitmap? get() = bmp

    override fun encodeJpeg(quality: Int, out: OutputStream): Boolean =
        bmp.compress(Bitmap.CompressFormat.JPEG, quality, out)

    override fun encodePng(out: OutputStream): Boolean =
        bmp.compress(Bitmap.CompressFormat.PNG, 100, out)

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
 * One decode unit for the export renderer: every cell that reuses [photoId] is drawn from a single decoded bitmap
 * whose target size covers the largest destination rectangle among [ops].
 */
internal data class PhotoDrawGroup(
    val photoId: String,
    val ops: List<DrawOp>,
    val targetWidth: Int,
    val targetHeight: Int,
)

/**
 * Groups photo ops by photoId (first-seen order) and computes one decode target per photo, so a 1000-tile mosaic
 * decodes each material at most once per export attempt instead of once per cell. Fill ops are skipped here because
 * the renderer paints them directly. Pure JVM code (no Android types) so the grouping policy is unit-testable.
 */
internal fun buildPhotoDrawGroups(
    plan: RenderPlan,
    materials: Map<String, RenderMaterial>,
    canvasWidth: Int,
    canvasHeight: Int,
): List<PhotoDrawGroup> {
    val order = LinkedHashMap<String, MutableList<DrawOp>>()
    val targets = HashMap<String, IntArray>()
    for (op in plan.ops) {
        if (op.fillArgb != null) continue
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
        // Destination rectangle computed exactly like RectF(left * w, top * h, right * w, bottom * h).
        val dstWidth = op.dst.right * canvasWidth - op.dst.left * canvasWidth
        val dstHeight = op.dst.bottom * canvasHeight - op.dst.top * canvasHeight
        // Smallest decode target that still covers the destination rectangle for this crop window.
        val targetW = min(material.width, max(1, ceil(dstWidth / cropW).toInt()))
        val targetH = min(material.height, max(1, ceil(dstHeight / cropH).toInt()))
        order.getOrPut(photoId) { ArrayList() }.add(op)
        val target = targets.getOrPut(photoId) { intArrayOf(1, 1) }
        if (targetW > target[0]) target[0] = targetW
        if (targetH > target[1]) target[1] = targetH
    }
    return order.map { (photoId, ops) ->
        val target = targets.getValue(photoId)
        PhotoDrawGroup(photoId = photoId, ops = ops, targetWidth = target[0], targetHeight = target[1])
    }
}

/**
 * 4x5 colour matrix for [ColorGrade]: Out_c = gain_c * in_c + offset_c (offsets normalised 0..1, matrix translation
 * uses 0..255 units). Identical layout to AndroidCanvasPlanRenderer.drawPhoto so preview and export match.
 */
internal fun colorGradeMatrix(grade: ColorGrade): FloatArray = floatArrayOf(
    grade.redGain, 0f, 0f, 0f, grade.redOffset * 255f,
    0f, grade.greenGain, 0f, 0f, grade.greenOffset * 255f,
    0f, 0f, grade.blueGain, 0f, grade.blueOffset * 255f,
    0f, 0f, 0f, 1f, 0f,
)

/**
 * Renders a [RenderPlan] onto the tier bitmap. Photo ops are grouped by photoId so each material is decoded at most
 * once per attempt (at the smallest resolution that covers its largest destination rectangle), then kept in a bounded
 * L3 LRU cache. No full-resolution source file is ever decoded here: [RenderMaterial.file] is a working copy whose
 * short edge is at most 2048 px. Each cell still reports one progress callback, and an op's optional [ColorGrade] is
 * applied through a colour-matrix filter exactly like the preview renderer.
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

        // Background / solid fills first, preserving their plan order.
        for (op in params.plan.ops) {
            val fill = op.fillArgb ?: continue
            currentCoroutineContext().ensureActive()
            planRenderer.drawFill(canvas, op, width, height)
        }

        // One decode per distinct photoId; every cell reusing that photo is drawn from the same bitmap.
        val groups = buildPhotoDrawGroups(params.plan, materials, width, height)
        for (group in groups) {
            currentCoroutineContext().ensureActive()
            val key = DecodeKey(group.photoId, group.targetWidth, group.targetHeight)
            var transient: Bitmap? = null
            val cached = lru.get(key)
            val decoded: Bitmap
            if (cached != null && !cached.isRecycled) {
                decoded = cached
            } else {
                val material = materials[group.photoId]
                    ?: throw ExportFailureException(ExportErrorCode.MATERIAL_UNAVAILABLE, "material_missing", listOf(group.photoId))
                val fresh = try {
                    decoder.decodeSoftwareExact(material.file, group.targetWidth, group.targetHeight)
                } catch (ce: CancellationException) {
                    throw ce
                } catch (oom: OutOfMemoryError) {
                    throw oom
                } catch (t: Throwable) {
                    throw ExportFailureException(ExportErrorCode.MATERIAL_UNAVAILABLE, "decode_failed", listOf(group.photoId), t)
                }
                if (lru.put(key, fresh)) {
                    decoded = fresh
                } else {
                    // Larger than the whole cache budget: usable once, then released right after this photo's cells.
                    decoded = fresh
                    transient = fresh
                }
            }
            try {
                val dw = decoded.width
                val dh = decoded.height
                for (op in group.ops) {
                    currentCoroutineContext().ensureActive()
                    val crop = op.srcCrop
                        ?: throw ExportFailureException(ExportErrorCode.INVALID_REQUEST, "op_crop_missing")
                    dst.set(
                        op.dst.left * width,
                        op.dst.top * height,
                        op.dst.right * width,
                        op.dst.bottom * height,
                    )
                    val sl = (crop.left * dw).roundToInt().coerceIn(0, dw - 1)
                    val st = (crop.top * dh).roundToInt().coerceIn(0, dh - 1)
                    val sr = (crop.right * dw).roundToInt().coerceIn(sl + 1, dw)
                    val sb = (crop.bottom * dh).roundToInt().coerceIn(st + 1, dh)
                    src.set(sl, st, sr, sb)
                    val grade = op.colorGrade
                    val previousFilter = paint.colorFilter
                    if (grade != null) {
                        paint.colorFilter = ColorMatrixColorFilter(ColorMatrix(colorGradeMatrix(grade)))
                    }
                    try {
                        canvas.drawBitmap(decoded, src, dst, paint)
                    } finally {
                        paint.colorFilter = previousFilter
                    }
                    completed++
                    onProgress(completed)
                }
            } finally {
                transient?.let { if (!it.isRecycled) it.recycle() }
            }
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
