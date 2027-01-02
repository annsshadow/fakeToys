package com.faketoys.photomosaic.export

import android.content.ContentResolver
import android.content.ContentValues
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import androidx.annotation.RequiresApi
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportImageFormat
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import java.io.File
import java.io.FileInputStream
import java.io.IOException
import java.io.OutputStream

/** Where a successful export landed. [relativeLocation] is e.g. `Pictures/PhotoMosaic` for the gallery, null for SAF. */
internal class Publication(val outputUri: String, val displayName: String, val relativeLocation: String?)

internal interface ExportPublisher {
    /**
     * Copies [jpgFile] into the target. [onPendingUri] is invoked once a pending destination exists (before bytes are
     * written) and receives the URI string to persist in the journal. On failure the implementation removes any
     * pending destination best-effort before throwing [ExportFailureException]. [onCommit] is the atomic gate right
     * before a destination becomes visible: returning false means cancellation won before publication, so the pending
     * destination must be removed; returning true commits the publication irrevocably. [onCommitFailed] rolls that
     * claim back if the final write itself fails.
     */
    suspend fun publish(
        jpgFile: File,
        displayName: String,
        width: Int,
        height: Int,
        onPendingUri: (String?) -> Unit,
        onCommit: () -> Boolean = { true },
        onCommitFailed: () -> Unit = {},
    ): Publication

    /**
     * Format-aware publication used by the new export options (JPEG or PNG). The default delegates to the legacy
     * [publish] so existing JVM doubles keep compiling; Android publishers override it to write the matching MIME type
     * and fallback file extension.
     */
    suspend fun publishWithFormat(
        sourceFile: File,
        displayName: String,
        width: Int,
        height: Int,
        format: ExportImageFormat,
        onPendingUri: (String?) -> Unit,
        onCommit: () -> Boolean = { true },
        onCommitFailed: () -> Unit = {},
    ): Publication = publish(sourceFile, displayName, width, height, onPendingUri, onCommit, onCommitFailed)

    /** Best-effort removal of a pending destination row/document (used on cancel and before OOM retry). */
    fun cleanupPending()
    fun release()
}

internal const val GALLERY_RELATIVE_PATH = "Pictures/PhotoMosaic"
private const val COPY_BUFFER_BYTES = 64 * 1024

/** File copy that checks coroutine cancellation between chunks and never buffers the whole JPEG in memory. */
internal suspend fun copyFileSuspending(source: File, out: OutputStream) {
    FileInputStream(source).use { input ->
        val buffer = ByteArray(COPY_BUFFER_BYTES)
        while (true) {
            currentCoroutineContext().ensureActive()
            val read = input.read(buffer)
            if (read < 0) break
            out.write(buffer, 0, read)
        }
        out.flush()
    }
}

/**
 * Android 10+ gallery publisher: inserts a pending MediaStore image row, writes the JPEG into it, then clears
 * IS_PENDING so only complete images become visible to other apps.
 */
@RequiresApi(Build.VERSION_CODES.Q)
internal class GalleryPublisher(private val resolver: ContentResolver) : ExportPublisher {

    private var pendingUri: Uri? = null

    override suspend fun publish(
        jpgFile: File,
        displayName: String,
        width: Int,
        height: Int,
        onPendingUri: (String?) -> Unit,
        onCommit: () -> Boolean,
        onCommitFailed: () -> Unit,
    ): Publication = publishWithFormat(
        sourceFile = jpgFile,
        displayName = displayName,
        width = width,
        height = height,
        format = ExportImageFormat.JPEG,
        onPendingUri = onPendingUri,
        onCommit = onCommit,
        onCommitFailed = onCommitFailed,
    )

    override suspend fun publishWithFormat(
        sourceFile: File,
        displayName: String,
        width: Int,
        height: Int,
        format: ExportImageFormat,
        onPendingUri: (String?) -> Unit,
        onCommit: () -> Boolean,
        onCommitFailed: () -> Unit,
    ): Publication {
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, displayName)
            put(MediaStore.MediaColumns.MIME_TYPE, format.mimeType)
            put(MediaStore.MediaColumns.RELATIVE_PATH, GALLERY_RELATIVE_PATH)
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val collection = MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        val uri: Uri = try {
            resolver.insert(collection, values)
        } catch (se: SecurityException) {
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "insert_denied", cause = se)
        } catch (t: Throwable) {
            throw IoFailures.classify(t, ExportErrorCode.SAVE_FAILED, "insert_failed")
        } ?: throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "insert_null")
        pendingUri = uri
        try {
            onPendingUri(uri.toString())
        } catch (io: IOException) {
            cleanupPending()
            throw IoFailures.classify(io, ExportErrorCode.SAVE_FAILED, "journal_failed")
        } catch (t: Throwable) {
            cleanupPending()
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "journal_failed", cause = t)
        }
        try {
            val out = resolver.openOutputStream(uri) ?: throw IOException("gallery_output_stream_null")
            out.use { stream -> copyFileSuspending(sourceFile, stream) }
        } catch (ce: CancellationException) {
            throw ce
        } catch (io: IOException) {
            val deleted = deletePendingBlocking()
            throw IoFailures.classify(io, ExportErrorCode.SAVE_FAILED, if (deleted) "copy_failed" else "copy_failed_cleanup_failed")
        } catch (se: SecurityException) {
            val deleted = deletePendingBlocking()
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, if (deleted) "copy_denied" else "copy_denied_cleanup_failed", cause = se)
        } catch (t: Throwable) {
            val deleted = deletePendingBlocking()
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, if (deleted) "copy_failed" else "copy_failed_cleanup_failed", cause = t)
        }
        if (pendingUri == null) {
            // publish() was cancelled concurrently; the pending row has already been removed.
            throw CancellationException("publish_cancelled")
        }
        if (!onCommit()) {
            // Cancellation won the commit gate: clear IS_PENDING=0 is never executed, so no image is published.
            deletePendingBlocking()
            throw CancellationException("publish_cancelled_before_finalize")
        }
        val finalized = try {
            val done = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
            resolver.update(uri, done, null, null) > 0
        } catch (_: Throwable) {
            false
        }
        if (!finalized) {
            onCommitFailed()
            deletePendingBlocking()
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "finalize_failed")
        }
        pendingUri = null
        return Publication(uri.toString(), displayName, GALLERY_RELATIVE_PATH)
    }

    private fun deletePendingBlocking(): Boolean {
        val uri = pendingUri ?: return true
        pendingUri = null
        return try {
            resolver.delete(uri, null, null)
            true
        } catch (_: Throwable) {
            false
        }
    }

    override fun cleanupPending() {
        deletePendingBlocking()
    }

    override fun release() {
        pendingUri = null
    }
}

/**
 * SAF (CreateDocument) publisher. `openOutputStream(uri, "w")` truncates the user-chosen document; a failure or
 * cancellation removes that document so a half-written file is never left behind.
 */
internal class DocumentPublisher(
    private val access: SafDocumentAccess,
    private val documentUri: String,
) : ExportPublisher {

    private var pendingDocument: String? = null

    override suspend fun publish(
        jpgFile: File,
        displayName: String,
        width: Int,
        height: Int,
        onPendingUri: (String?) -> Unit,
        onCommit: () -> Boolean,
        onCommitFailed: () -> Unit,
    ): Publication = publishWithFormat(
        sourceFile = jpgFile,
        displayName = displayName,
        width = width,
        height = height,
        format = ExportImageFormat.JPEG,
        onPendingUri = onPendingUri,
        onCommit = onCommit,
        onCommitFailed = onCommitFailed,
    )

    override suspend fun publishWithFormat(
        sourceFile: File,
        displayName: String,
        width: Int,
        height: Int,
        format: ExportImageFormat,
        onPendingUri: (String?) -> Unit,
        onCommit: () -> Boolean,
        onCommitFailed: () -> Unit,
    ): Publication {
        val out: OutputStream = try {
            access.openOutputStream()
        } catch (se: SecurityException) {
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "saf_open_denied", cause = se)
        } catch (t: Throwable) {
            throw IoFailures.classify(t, ExportErrorCode.SAVE_FAILED, "saf_open_failed")
        } ?: throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "saf_open_failed")
        pendingDocument = documentUri
        try {
            onPendingUri(documentUri)
        } catch (t: Throwable) {
            deleteDocumentBestEffort()
            try {
                out.close()
            } catch (_: Throwable) {
                // ignore close failure while aborting
            }
            if (t is IOException) throw IoFailures.classify(t, ExportErrorCode.SAVE_FAILED, "journal_failed")
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "journal_failed", cause = t)
        }
        try {
            out.use { stream -> copyFileSuspending(sourceFile, stream) }
        } catch (ce: CancellationException) {
            // The coordinator calls cleanupPending() during cancellation cleanup.
            throw ce
        } catch (io: IOException) {
            val deleted = deleteDocumentBestEffort()
            throw IoFailures.classify(io, ExportErrorCode.SAVE_FAILED, if (deleted) "saf_copy_failed" else "saf_delete_failed")
        } catch (se: SecurityException) {
            val deleted = deleteDocumentBestEffort()
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, if (deleted) "saf_write_denied" else "saf_delete_failed", cause = se)
        } catch (t: Throwable) {
            val deleted = deleteDocumentBestEffort()
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, if (deleted) "saf_copy_failed" else "saf_delete_failed", cause = t)
        }
        if (pendingDocument == null) {
            // publish() was cancelled concurrently; the document has already been removed.
            throw CancellationException("saf_publish_cancelled")
        }
        // SAF has no IS_PENDING state: this gate is the atomic point before the user-chosen document is published.
        if (!onCommit()) {
            // Cancellation won the commit gate; remove the written document so nothing is published.
            deleteDocumentBestEffort()
            throw CancellationException("saf_cancelled_before_commit")
        }
        val resolvedName = try {
            access.queryDisplayName()
        } catch (t: Throwable) {
            onCommitFailed()
            deleteDocumentBestEffort()
            throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "saf_finalize_failed", cause = t)
        } ?: documentUri.substringAfterLast('/', "export.${format.extension}")
        pendingDocument = null
        return Publication(documentUri, resolvedName, null)
    }

    private fun deleteDocumentBestEffort(): Boolean {
        val target = pendingDocument ?: return true
        pendingDocument = null
        return try {
            access.deleteDocument()
        } catch (_: Throwable) {
            false
        }
    }

    override fun cleanupPending() {
        deleteDocumentBestEffort()
    }

    override fun release() {
        pendingDocument = null
    }
}

/** Thin SAF boundary so DocumentPublisher's commit-gate state machine is deterministic on the JVM. */
internal interface SafDocumentAccess {
    fun openOutputStream(): OutputStream?
    suspend fun queryDisplayName(): String?
    fun deleteDocument(): Boolean
}

internal class AndroidSafDocumentAccess(
    private val resolver: ContentResolver,
    private val uri: Uri,
) : SafDocumentAccess {
    override fun openOutputStream(): OutputStream? = resolver.openOutputStream(uri, "w")

    override suspend fun queryDisplayName(): String? = try {
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (index >= 0) cursor.getString(index) else null
            } else {
                null
            }
        }
    } catch (_: Throwable) {
        null
    }

    override fun deleteDocument(): Boolean = try {
        DocumentsContract.deleteDocument(resolver, uri)
        true
    } catch (_: Throwable) {
        false
    }
}
