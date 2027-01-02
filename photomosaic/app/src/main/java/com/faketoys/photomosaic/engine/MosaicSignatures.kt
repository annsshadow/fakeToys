package com.faketoys.photomosaic.engine

/**
 * Read-only pixel access used by colour signature extraction. On Android this is backed by a software Bitmap;
 * JVM tests use in-memory arrays. Pure Kotlin so the sampling maths is unit-testable.
 */
interface PixelSource {
    val width: Int
    val height: Int
    /** Packed ARGB (alpha ignored). */
    fun argbAt(x: Int, y: Int): Int
}

/** Material colour signatures (engineering contract section 5.4). */
object MosaicSignatures {

    /** Arithmetic mean Lab of all pixels of [source] (the caller decodes candidate copies at 8x8). */
    fun tileSignature(source: PixelSource): LabColor {
        require(source.width > 0 && source.height > 0) { "source must not be empty" }
        var l = 0.0
        var a = 0.0
        var b = 0.0
        var n = 0
        for (y in 0 until source.height) {
            for (x in 0 until source.width) {
                val lab = ColorMath.argbToLab(source.argbAt(x, y))
                l += lab.l
                a += lab.a
                b += lab.b
                n++
            }
        }
        return LabColor((l / n).toFloat(), (a / n).toFloat(), (b / n).toFloat())
    }

    /**
     * Mean Lab of each main-photo cell, row-major (G entries). The main photo is cover-cropped by
     * [canvasAspect] around the focal point and each grid cell samples at most 16x16 pixels of its region.
     */
    fun mainCellTargets(
        source: PixelSource,
        canvasAspect: Float,
        focalX: Float,
        focalY: Float,
        cols: Int,
        rows: Int,
    ): List<LabColor> {
        require(source.width > 0 && source.height > 0) { "source must not be empty" }
        require(cols > 0 && rows > 0) { "grid must be positive" }
        val crop = CropMath.mainCoverCrop(source.width, source.height, canvasAspect, focalX, focalY)
        val out = ArrayList<LabColor>(cols * rows)
        for (row in 0 until rows) {
            for (col in 0 until cols) {
                val region = CropMath.cellRegion(crop, col, row, cols, rows)
                val points = CropMath.samplePoints(region, source.width, source.height)
                var l = 0.0
                var a = 0.0
                var b = 0.0
                for (p in points) {
                    val lab = ColorMath.argbToLab(source.argbAt(p.x, p.y))
                    l += lab.l
                    a += lab.a
                    b += lab.b
                }
                val n = points.size.toDouble()
                out.add(LabColor((l / n).toFloat(), (a / n).toFloat(), (b / n).toFloat()))
            }
        }
        return out
    }
}
