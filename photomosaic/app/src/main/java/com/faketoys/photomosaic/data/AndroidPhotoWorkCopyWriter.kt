package com.faketoys.photomosaic.data

import android.content.ContentResolver
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ImageDecoder
import android.net.Uri
import com.faketoys.photomosaic.contract.MAX_SOURCE_PIXELS
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PixelSize
import com.faketoys.photomosaic.contract.WORKING_COPY_JPEG_QUALITY
import com.faketoys.photomosaic.contract.WORKING_COPY_MAX_EDGE_PX
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import kotlin.math.roundToInt

/**
 * Bounded-memory Android adapter for one imported photo. It holds at most one decoded bitmap and,
 * while flattening alpha, one same-size ARGB_8888 scratch bitmap for this call. JPEG output has no
 * EXIF metadata from the source.
 */
internal class AndroidPhotoWorkCopyWriter(context: Context) : PhotoWorkCopyWriter {
    private val resolver: ContentResolver = context.applicationContext.contentResolver

    override fun write(targetFile: File, sourceUri: String, sourceMime: String?): PixelSize {
        if (isUnsupportedExplicitMime(sourceMime)) {
            throw ImportItemFailure(PhotoFailureReason.UNSUPPORTED_FORMAT)
        }
        var bitmap: Bitmap? = null
        try {
            val decoded = decodeBounded(Uri.parse(sourceUri))
            bitmap = decoded
            if (decoded.hasAlpha()) {
                val flattened = flattenTransparent(decoded)
                bitmap = flattened
                decoded.recycle()
            }
            val current = bitmap
            val size = PixelSize(current.width, current.height)
            encodeAtomically(current, size, targetFile)
            return size
        } finally {
            bitmap?.let { candidate ->
                if (!candidate.isRecycled) candidate.recycle()
            }
        }
    }

    private fun decodeBounded(uri: Uri): Bitmap {
        try {
            return ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, uri)) { decoder, info, _ ->
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                val width = info.size.width
                val height = info.size.height
                if (width <= 0 || height <= 0) throw DecodeSizeException()
                if (width.toLong() * height.toLong() > MAX_SOURCE_PIXELS) throw TooLargeException()
                val maxEdge = maxOf(width, height)
                val scale = minOf(1.0, WORKING_COPY_MAX_EDGE_PX.toDouble() / maxEdge.toDouble())
                val targetWidth = maxOf(1, (width * scale).roundToInt())
                val targetHeight = maxOf(1, (height * scale).roundToInt())
                decoder.setTargetSize(targetWidth, targetHeight)
            }
        } catch (failure: ImportItemFailure) {
            throw failure
        } catch (tooLarge: TooLargeException) {
            throw ImportItemFailure(PhotoFailureReason.TOO_LARGE)
        } catch (oom: OutOfMemoryError) {
            throw ImportItemFailure(PhotoFailureReason.DECODE_FAILED)
        } catch (unsupported: UnsupportedOperationException) {
            throw ImportItemFailure(PhotoFailureReason.UNSUPPORTED_FORMAT)
        } catch (decode: ImageDecoder.DecodeException) {
            if (hasCause<TooLargeException>(decode)) throw ImportItemFailure(PhotoFailureReason.TOO_LARGE)
            throw ImportItemFailure(PhotoFailureReason.DECODE_FAILED)
        } catch (security: SecurityException) {
            throw ImportItemFailure(PhotoFailureReason.READ_FAILED)
        } catch (io: IOException) {
            throw ImportItemFailure(PhotoFailureReason.READ_FAILED)
        } catch (other: RuntimeException) {
            throw ImportItemFailure(PhotoFailureReason.DECODE_FAILED)
        }
    }

    private fun flattenTransparent(original: Bitmap): Bitmap {
        var composed: Bitmap? = null
        try {
            composed = Bitmap.createBitmap(original.width, original.height, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(composed)
            canvas.drawColor(Color.WHITE)
            canvas.drawBitmap(original, 0f, 0f, null)
            val result = composed
            composed = null
            return result
        } catch (oom: OutOfMemoryError) {
            throw ImportItemFailure(PhotoFailureReason.DECODE_FAILED)
        } finally {
            composed?.let { candidate ->
                if (!candidate.isRecycled) candidate.recycle()
            }
        }
    }

    private fun encodeAtomically(bitmap: Bitmap, size: PixelSize, targetFile: File) {
        val parent = targetFile.parentFile ?: throw ImportItemFailure(PhotoFailureReason.WRITE_FAILED)
        if (!parent.exists() && !parent.mkdirs() && !parent.isDirectory) {
            throw ImportItemFailure(PhotoFailureReason.WRITE_FAILED)
        }
        if (parent.usableSpace < MIN_ENCODE_HEADROOM_BYTES) {
            throw ImportItemFailure(PhotoFailureReason.OUT_OF_SPACE)
        }
        val partFile = WorkingCopyPaths.partFileFor(targetFile)
        try {
            var stream: FileOutputStream? = null
            try {
                stream = FileOutputStream(partFile)
                val ok = bitmap.compress(Bitmap.CompressFormat.JPEG, WORKING_COPY_JPEG_QUALITY, stream)
                stream.flush()
                stream.close()
                stream = null
                if (!ok) throw ImportItemFailure(PhotoFailureReason.WRITE_FAILED)
            } catch (failure: ImportItemFailure) {
                throw failure
            } catch (io: IOException) {
                throw ImportItemFailure(PhotoFailureReason.WRITE_FAILED)
            } catch (security: SecurityException) {
                throw ImportItemFailure(PhotoFailureReason.WRITE_FAILED)
            } catch (other: RuntimeException) {
                throw ImportItemFailure(PhotoFailureReason.WRITE_FAILED)
            } finally {
                stream?.let { open -> runCatching { open.close() } }
            }
            if (!partFile.renameTo(targetFile)) {
                throw ImportItemFailure(PhotoFailureReason.WRITE_FAILED)
            }
        } finally {
            runCatching { if (partFile.exists()) partFile.delete() }
        }
        // Keep size referenced here to guard accidental removal of the recorded dimensions.
        check(size.width > 0 && size.height > 0)
    }

    private inline fun <reified T : Throwable> hasCause(error: Throwable): Boolean {
        var current: Throwable? = error.cause
        while (current != null) {
            if (current is T) return true
            current = current.cause
        }
        return false
    }

    private class TooLargeException : RuntimeException()

    private class DecodeSizeException : RuntimeException()

    private companion object {
        const val MIN_ENCODE_HEADROOM_BYTES = 8L * 1024L * 1024L
    }
}

/** Header/dimension probe for retrying an UNAVAILABLE row without touching its original source URI. */
internal class AndroidWorkingCopyInspector : WorkingCopyInspector {
    override fun inspect(file: File): PixelSize? {
        if (!file.isFile || !file.canRead() || file.length() <= 0L) return null
        var bitmap: Bitmap? = null
        return try {
            var probed: PixelSize? = null
            bitmap = ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, info, _ ->
                val width = info.size.width
                val height = info.size.height
                if (width <= 0 || height <= 0) throw DecodeSizeException()
                probed = PixelSize(width, height)
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                decoder.setTargetSize(1, 1)
            }
            probed
        } catch (_: Throwable) {
            null
        } finally {
            bitmap?.let { candidate ->
                if (!candidate.isRecycled) candidate.recycle()
            }
        }
    }

    private class DecodeSizeException : RuntimeException()
}
