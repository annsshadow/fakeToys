package com.faketoys.photomosaic.data

import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PixelSize
import java.io.File

/** Item-level failure raised by the Android decoder/encoder adapter; never carries a source URI. */
internal class ImportItemFailure(val reason: PhotoFailureReason) : RuntimeException(reason.name)

internal fun interface PhotoWorkCopyWriter {
    /**
     * Decodes [sourceUri], applies EXIF orientation and transparency flattening, then writes the
     * bounded JPEG to [targetFile] via an atomic `.part` rename. Must throw [ImportItemFailure]
     * with a contract reason for expected decode/read/quota/write failures.
     */
    fun write(targetFile: File, sourceUri: String, sourceMime: String?): PixelSize
}

internal fun interface SourceMimeResolver {
    fun getType(uri: String): String?
}

internal fun interface WorkingCopyInspector {
    /** Returns the direction-corrected dimensions when [file] has a decodable header, else null. */
    fun inspect(file: File): PixelSize?
}
