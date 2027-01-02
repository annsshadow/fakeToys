package com.faketoys.photomosaic.engine

import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.DrawOp
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.NormRect
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.WallSpacing
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt

/** A READY photo reduced to what layout needs: identity and oriented working-copy pixel size. */
data class PhotoRef(val id: String, val width: Int, val height: Int)

/**
 * Photo-wall grid planner (engineering contract section 5.1). Pure Kotlin, deterministic.
 *
 * Unit-height canvas: width = a, height = 1. Cell widths are equal inside a row, all rows share one height,
 * outer margins equal the inner gap. Normalised rectangles divide x by a; y is already in unit-height space.
 */
object WallGridPlanner {

    /** Import order for `seed == null`, otherwise the frozen Fisher-Yates order. */
    fun ordered(photos: List<PhotoRef>, shuffleSeed: Long?): List<PhotoRef> {
        if (shuffleSeed == null) return photos.toList()
        val arr = photos.toMutableList()
        val rng = kotlin.random.Random(shuffleSeed)
        for (i in arr.size - 1 downTo 1) {
            val j = rng.nextInt(i + 1)
            val tmp = arr[i]
            arr[i] = arr[j]
            arr[j] = tmp
        }
        return arr
    }

    fun plan(
        projectId: String,
        frame: FrameRatio,
        spacing: WallSpacing,
        background: BackgroundPreset,
        photos: List<PhotoRef>,
        shuffleSeed: Long?,
    ): RenderPlan {
        require(photos.isNotEmpty()) { "wall requires at least one photo" }
        val ordered = ordered(photos, shuffleSeed)
        val a = frameAspect(frame)
        val v = ordered.size
        val r = sqrt(v.toDouble() / a.toDouble()).roundToInt().coerceIn(1, v)
        val q = v / r
        val rem = v % r
        val g = spacing.gapFraction * min(a, 1f)
        val hr = (1f - (r + 1) * g) / r
        val ops = ArrayList<DrawOp>(v + 1)
        ops.add(DrawOp(photoId = null, dst = NormRect(0f, 0f, 1f, 1f), srcCrop = null, fillArgb = background.argb))
        var index = 0
        for (i in 0 until r) {
            val cnt = q + (if (i < rem) 1 else 0)
            val y = g + i * (hr + g)
            val wc = (a - (cnt + 1) * g) / cnt
            for (j in 0 until cnt) {
                val x = g + j * (wc + g)
                val photo = ordered[index++]
                val dst = NormRect(
                    left = x / a,
                    top = y,
                    right = (x + wc) / a,
                    bottom = y + hr,
                )
                val crop = CropMath.coverCentered(photo.width, photo.height, cellAspect = wc / hr)
                ops.add(DrawOp(photoId = photo.id, dst = dst, srcCrop = crop, fillArgb = null))
            }
        }
        val used = ordered.map { it.id }
        val hash = RenderPlanBuilder.wallLayoutHash(frame, spacing, background, ordered, shuffleSeed)
        return RenderPlan(
            projectId = projectId,
            mode = ProjectMode.WALL,
            frame = frame,
            canvasAspect = a,
            gridCols = q + (if (rem > 0) 1 else 0),
            gridRows = r,
            ops = ops,
            usedPhotoIds = used,
            cellCount = v,
            layoutHash = hash,
        )
    }
}
