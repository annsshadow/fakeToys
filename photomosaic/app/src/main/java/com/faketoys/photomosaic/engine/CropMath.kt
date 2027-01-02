package com.faketoys.photomosaic.engine

import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.SourceCrop
import kotlin.math.ceil
import kotlin.math.floor

/** Output aspect ratio (width / height) of a frame, as Float. */
fun frameAspect(frame: FrameRatio): Float = frame.widthRatio.toFloat() / frame.heightRatio.toFloat()

/** Crop geometry: centered cover crops for tiles and a focal cover crop plus sampling for the main photo. */
object CropMath {

    /** Cover crop of a source image inside a cell of aspect [cellAspect] (width / height). */
    fun coverCentered(photoWidth: Int, photoHeight: Int, cellAspect: Float): SourceCrop {
        require(photoWidth > 0 && photoHeight > 0) { "photo size must be positive" }
        require(cellAspect > 0f) { "cellAspect must be positive" }
        val photoAspect = photoWidth.toFloat() / photoHeight.toFloat()
        return if (photoAspect > cellAspect) {
            val cropW = cellAspect / photoAspect
            val left = (1f - cropW) / 2f
            SourceCrop(left = left, top = 0f, right = left + cropW, bottom = 1f)
        } else {
            val cropH = photoAspect / cellAspect
            val top = (1f - cropH) / 2f
            SourceCrop(left = 0f, top = top, right = 1f, bottom = top + cropH)
        }
    }

    /** Main-photo cover crop in oriented source pixels (contract section 5.4). */
    data class MainCrop(val x0: Float, val y0: Float, val cropW: Float, val cropH: Float)

    /** Source-pixel rectangle of one main-photo cell. */
    data class SourceRegion(val left: Float, val top: Float, val right: Float, val bottom: Float)

    data class SamplePoint(val x: Int, val y: Int)

    fun mainCoverCrop(
        srcWidth: Int,
        srcHeight: Int,
        canvasAspect: Float,
        focalX: Float,
        focalY: Float,
    ): MainCrop {
        require(srcWidth > 0 && srcHeight > 0) { "source size must be positive" }
        require(canvasAspect > 0f) { "canvasAspect must be positive" }
        val w = srcWidth.toFloat()
        val h = srcHeight.toFloat()
        val cropW: Float
        val cropH: Float
        if (w / h > canvasAspect) {
            cropW = h * canvasAspect
            cropH = h
        } else {
            cropW = w
            cropH = w / canvasAspect
        }
        val fx = focalX.coerceIn(0f, 1f)
        val fy = focalY.coerceIn(0f, 1f)
        return MainCrop(x0 = (w - cropW) * fx, y0 = (h - cropH) * fy, cropW = cropW, cropH = cropH)
    }

    fun cellRegion(crop: MainCrop, col: Int, row: Int, cols: Int, rows: Int): SourceRegion {
        require(col in 0 until cols && row in 0 until rows && cols > 0 && rows > 0)
        val left = crop.x0 + col * crop.cropW / cols
        val right = crop.x0 + (col + 1) * crop.cropW / cols
        val top = crop.y0 + row * crop.cropH / rows
        val bottom = crop.y0 + (row + 1) * crop.cropH / rows
        return SourceRegion(left = left, top = top, right = right, bottom = bottom)
    }

    /**
     * Deterministic sampling points for a cell region, at most tile*tile (256) points.
     *
     * Pixel bounds are the integers in [floor(left), ceil(right)) x [floor(top), ceil(bottom)) clamped to the
     * source. When the region contains at most tile*tile pixels every pixel is sampled. Otherwise the region is
     * split into tile x tile sub-blocks and the integer coordinate of each sub-block centre is sampled.
     */
    fun samplePoints(region: SourceRegion, srcWidth: Int, srcHeight: Int, tile: Int = 16): List<SamplePoint> {
        require(srcWidth > 0 && srcHeight > 0) { "source size must be positive" }
        require(tile >= 1) { "tile must be positive" }
        val xStart = floor(region.left.toDouble()).toInt().coerceIn(0, srcWidth - 1)
        val xEnd = ceil(region.right.toDouble()).toInt().coerceIn(xStart + 1, srcWidth)
        val yStart = floor(region.top.toDouble()).toInt().coerceIn(0, srcHeight - 1)
        val yEnd = ceil(region.bottom.toDouble()).toInt().coerceIn(yStart + 1, srcHeight)
        val rw = xEnd - xStart
        val rh = yEnd - yStart
        val out = ArrayList<SamplePoint>(tile * tile)
        if (rw * rh <= tile * tile) {
            for (y in yStart until yEnd) {
                for (x in xStart until xEnd) out.add(SamplePoint(x, y))
            }
            return out
        }
        for (sy in 0 until tile) {
            val top = yStart + sy.toDouble() * rh / tile
            val bottom = yStart + (sy + 1).toDouble() * rh / tile
            val cy = ((top + bottom) / 2.0).toInt().coerceIn(yStart, yEnd - 1)
            for (sx in 0 until tile) {
                val l = xStart + sx.toDouble() * rw / tile
                val r = xStart + (sx + 1).toDouble() * rw / tile
                val cx = ((l + r) / 2.0).toInt().coerceIn(xStart, xEnd - 1)
                out.add(SamplePoint(cx, cy))
            }
        }
        return out
    }
}
