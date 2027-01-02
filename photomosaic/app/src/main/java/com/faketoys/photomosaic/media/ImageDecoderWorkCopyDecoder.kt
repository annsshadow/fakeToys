package com.faketoys.photomosaic.media

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.io.File
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * Decode operations on an already oriented working-copy JPEG. All calls are blocking; invoke them on a
 * background dispatcher. Implemented with android.graphics.ImageDecoder (API 28+, minSdk of the app).
 */
internal interface WorkCopyDecodeOps {
    /** Software ARGB_8888 bitmap resized to [targetWidth] x [targetHeight]. */
    fun decodeSoftwareExact(file: File, targetWidth: Int, targetHeight: Int): Bitmap

    /** Software bitmap at the natural working-copy size. */
    fun decodeSoftwareNatural(file: File): Bitmap

    /** Software bitmap fitted inside [maxLongEdge] without upscaling. */
    fun decodeSoftwareFit(file: File, maxLongEdge: Int): Bitmap

    /** Hardware bitmap fitted inside [maxLongEdge] without upscaling. */
    fun decodeHardwareFit(file: File, maxLongEdge: Int): Bitmap
}

/**
 * Real ImageDecoder-backed decoder (L1 generation / L3 export use the software allocator; preview requests the
 * hardware allocator and falls back to software once when hardware allocation is not supported).
 */
internal class ImageDecoderWorkCopyDecoder : WorkCopyDecodeOps, TileDecoder {

    override fun decodeSoftwareExact(file: File, targetWidth: Int, targetHeight: Int): Bitmap =
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, _, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetSize(targetWidth.coerceAtLeast(1), targetHeight.coerceAtLeast(1))
        }

    override fun decodeSoftwareNatural(file: File): Bitmap =
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, _, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        }

    override fun decodeSoftwareFit(file: File, maxLongEdge: Int): Bitmap =
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, info, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            applyFit(decoder, info.size.width, info.size.height, maxLongEdge)
        }

    override fun decodeHardwareFit(file: File, maxLongEdge: Int): Bitmap =
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, info, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_HARDWARE
            applyFit(decoder, info.size.width, info.size.height, maxLongEdge)
        }

    /** Preview tile decode: hardware first, software retry exactly once when hardware allocation fails. */
    override fun decode(file: File, bucket: Int): ImageBitmap {
        val bitmap = try {
            decodeHardwareFit(file, bucket)
        } catch (e: IllegalStateException) {
            decodeSoftwareFit(file, bucket)
        } catch (e: ImageDecoder.DecodeException) {
            decodeSoftwareFit(file, bucket)
        }
        return bitmap.asImageBitmap()
    }

    private fun applyFit(decoder: ImageDecoder, width: Int, height: Int, maxLongEdge: Int) {
        val longEdge = max(width, height)
        if (longEdge > maxLongEdge) {
            val scale = maxLongEdge.toDouble() / longEdge.toDouble()
            decoder.setTargetSize(
                max(1, (width * scale).roundToInt()),
                max(1, (height * scale).roundToInt()),
            )
        }
    }
}
