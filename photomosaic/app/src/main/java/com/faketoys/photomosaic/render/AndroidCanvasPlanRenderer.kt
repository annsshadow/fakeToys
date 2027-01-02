package com.faketoys.photomosaic.render

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import com.faketoys.photomosaic.contract.DrawOp
import com.faketoys.photomosaic.contract.NormRect
import com.faketoys.photomosaic.contract.SourceCrop

/**
 * Canvas driver for [DrawOp]s produced by the pure engine. It contains no layout logic: rectangles and crops are
 * taken verbatim from the plan and only scaled from normalised [0,1] coordinates to canvas pixels.
 */
class AndroidCanvasPlanRenderer {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val dst = RectF()
    private val srcFloat = RectF()
    private val src = Rect()

    /** Pixel destination of a normalised rectangle inside a [canvasWidth] x [canvasHeight] canvas. */
    fun dstPx(rect: NormRect, canvasWidth: Int, canvasHeight: Int): RectF =
        RectF(rect.left * canvasWidth, rect.top * canvasHeight, rect.right * canvasWidth, rect.bottom * canvasHeight)

    /** Pixel source rectangle of a normalised crop inside a [bitmapWidth] x [bitmapHeight] bitmap. */
    fun srcPx(crop: SourceCrop, bitmapWidth: Int, bitmapHeight: Int): RectF =
        RectF(crop.left * bitmapWidth, crop.top * bitmapHeight, crop.right * bitmapWidth, crop.bottom * bitmapHeight)

    fun drawFill(canvas: Canvas, op: DrawOp, canvasWidth: Int, canvasHeight: Int) {
        val color = op.fillArgb ?: return
        val fullCanvas = op.dst.left <= 0f && op.dst.top <= 0f && op.dst.right >= 1f && op.dst.bottom >= 1f
        if (fullCanvas) {
            canvas.drawColor(color)
        } else {
            paint.style = Paint.Style.FILL
            val previous = paint.color
            paint.color = color
            dst.set(
                op.dst.left * canvasWidth,
                op.dst.top * canvasHeight,
                op.dst.right * canvasWidth,
                op.dst.bottom * canvasHeight,
            )
            canvas.drawRect(dst, paint)
            paint.color = previous
        }
    }

    fun drawPhoto(canvas: Canvas, op: DrawOp, bitmap: Bitmap, canvasWidth: Int, canvasHeight: Int) {
        val crop = op.srcCrop ?: return
        dst.set(
            op.dst.left * canvasWidth,
            op.dst.top * canvasHeight,
            op.dst.right * canvasWidth,
            op.dst.bottom * canvasHeight,
        )
        srcFloat.set(
            crop.left * bitmap.width,
            crop.top * bitmap.height,
            crop.right * bitmap.width,
            crop.bottom * bitmap.height,
        )
        srcFloat.round(src)
        if (src.isEmpty) {
            // Extremely thin crops still need a non-empty source rectangle for Canvas.drawBitmap.
            src.set(
                srcFloat.left.toInt().coerceIn(0, bitmap.width - 1),
                srcFloat.top.toInt().coerceIn(0, bitmap.height - 1),
                srcFloat.left.toInt().coerceIn(0, bitmap.width - 1) + 1,
                srcFloat.top.toInt().coerceIn(0, bitmap.height - 1) + 1,
            )
        }
        val grade = op.colorGrade
        val previousFilter = paint.colorFilter
        if (grade != null) {
            paint.colorFilter = ColorMatrixColorFilter(
                ColorMatrix(
                    floatArrayOf(
                        grade.redGain, 0f, 0f, 0f, grade.redOffset * 255f,
                        0f, grade.greenGain, 0f, 0f, grade.greenOffset * 255f,
                        0f, 0f, grade.blueGain, 0f, grade.blueOffset * 255f,
                        0f, 0f, 0f, 1f, 0f,
                    ),
                ),
            )
        }
        try {
            canvas.drawBitmap(bitmap, src, dst, paint)
        } finally {
            paint.colorFilter = previousFilter
        }
    }
}
