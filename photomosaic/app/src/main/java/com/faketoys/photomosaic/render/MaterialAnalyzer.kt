package com.faketoys.photomosaic.render

import android.graphics.Bitmap
import com.faketoys.photomosaic.contract.GENERATION_DEBOUNCE_MILLIS
import com.faketoys.photomosaic.engine.LabColor
import com.faketoys.photomosaic.engine.MosaicSignatures
import com.faketoys.photomosaic.engine.PerceptualMosaic
import com.faketoys.photomosaic.engine.PixelSource
import com.faketoys.photomosaic.engine.RegionAppearance
import com.faketoys.photomosaic.media.ImageDecoderWorkCopyDecoder
import com.faketoys.photomosaic.media.WorkCopyDecodeOps
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import java.io.File
import kotlin.coroutines.CoroutineContext

/**
 * Blocking material analysis for plan generation. Implementations decode working copies with the software
 * allocator and may throw any [Throwable] on decode failure; the coordinator maps that to
 * [com.faketoys.photomosaic.contract.GenerationError.MaterialUnreadable].
 */
internal interface MaterialAnalyzer {
    /** Mean Lab of each main-photo cell, row-major (G entries). */
    fun mainCellTargets(
        file: File,
        canvasAspect: Float,
        focalX: Float,
        focalY: Float,
        cols: Int,
        rows: Int,
    ): List<LabColor>

    /** 8x8 signature of one candidate working copy. */
    fun tileSignature(file: File): LabColor
}

/** Optional richer analysis used by the perceptual mosaic path; legacy fakes need not implement it. */
internal interface PerceptualMaterialAnalyzer {
    fun perceptualMainCells(
        file: File,
        canvasAspect: Float,
        focalX: Float,
        focalY: Float,
        cols: Int,
        rows: Int,
    ): List<RegionAppearance>

    fun perceptualTileAppearance(file: File, photoWidth: Int, photoHeight: Int, cellAspect: Float): RegionAppearance
}

/** Production analyzer: ImageDecoder software decode + [MosaicSignatures]. */
internal class AndroidMaterialAnalyzer(private val decoder: WorkCopyDecodeOps) : MaterialAnalyzer, PerceptualMaterialAnalyzer {

    override fun mainCellTargets(
        file: File,
        canvasAspect: Float,
        focalX: Float,
        focalY: Float,
        cols: Int,
        rows: Int,
    ): List<LabColor> {
        val bitmap = decoder.decodeSoftwareNatural(file)
        try {
            return MosaicSignatures.mainCellTargets(BitmapPixelSource(bitmap), canvasAspect, focalX, focalY, cols, rows)
        } finally {
            bitmap.recycle()
        }
    }

    override fun tileSignature(file: File): LabColor {
        val bitmap = decoder.decodeSoftwareExact(file, TILE_SIGNATURE_EDGE, TILE_SIGNATURE_EDGE)
        try {
            return MosaicSignatures.tileSignature(BitmapPixelSource(bitmap))
        } finally {
            bitmap.recycle()
        }
    }

    override fun perceptualMainCells(
        file: File,
        canvasAspect: Float,
        focalX: Float,
        focalY: Float,
        cols: Int,
        rows: Int,
    ): List<RegionAppearance> {
        val bitmap = decoder.decodeSoftwareFit(file, MAIN_ANALYSIS_LONG_EDGE)
        try {
            return PerceptualMosaic.targetCells(BitmapPixelSource(bitmap), canvasAspect, focalX, focalY, cols, rows)
        } finally {
            bitmap.recycle()
        }
    }

    override fun perceptualTileAppearance(file: File, photoWidth: Int, photoHeight: Int, cellAspect: Float): RegionAppearance {
        val bitmap = decoder.decodeSoftwareExact(file, PERCEPTUAL_SIGNATURE_EDGE, PERCEPTUAL_SIGNATURE_EDGE)
        try {
            return PerceptualMosaic.tileAppearance(BitmapPixelSource(bitmap), photoWidth, photoHeight, cellAspect)
        } finally {
            bitmap.recycle()
        }
    }

    private class BitmapPixelSource(private val bitmap: Bitmap) : PixelSource {
        override val width: Int get() = bitmap.width
        override val height: Int get() = bitmap.height
        override fun argbAt(x: Int, y: Int): Int = bitmap.getPixel(x, y)
    }

    private companion object {
        const val TILE_SIGNATURE_EDGE = 8
        const val PERCEPTUAL_SIGNATURE_EDGE = 32
        const val MAIN_ANALYSIS_LONG_EDGE = 2048
    }
}

/** Injectables of [DefaultGenerationCoordinator] (internal so JVM tests can run the real state machine). */
internal interface GenerationEnvironment {
    val analyzer: MaterialAnalyzer
    /** Context for blocking material work; null keeps the coordinator's caller context (tests). */
    val workContext: CoroutineContext?
    val debounceMillis: Long
}

internal class DefaultGenerationEnvironment(
    override val analyzer: MaterialAnalyzer = AndroidMaterialAnalyzer(ImageDecoderWorkCopyDecoder()),
    workDispatcher: CoroutineDispatcher = Dispatchers.Default,
    override val debounceMillis: Long = GENERATION_DEBOUNCE_MILLIS,
) : GenerationEnvironment {
    // Contract section 8: material decoding runs on Dispatchers.Default limited to 2 parallel jobs.
    override val workContext: CoroutineContext = workDispatcher.limitedParallelism(2)
}
