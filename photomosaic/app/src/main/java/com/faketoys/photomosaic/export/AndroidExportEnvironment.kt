package com.faketoys.photomosaic.export

import android.app.ActivityManager
import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.provider.DocumentsContract
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportTarget
import java.io.File
import java.util.UUID

/**
 * Platform services the export coordinator needs. Kept as an interface so the whole state machine can be unit-tested
 * on the JVM with deterministic fakes (OOM, ENOSPC, cancellations, journal recovery).
 */
internal interface ExportEnvironment {
    val workDir: File
    val clock: () -> Long
    val newId: () -> String
    val supportsGallery: Boolean
    fun createOutput(width: Int, height: Int): ExportOutput
    fun createRenderer(params: RenderParams): ExportRenderer
    fun createPublisher(target: ExportTarget): ExportPublisher

    /** Best-effort deletion of a journal-recorded pending destination (MediaStore row or SAF document). */
    fun deletePendingUri(uri: String)

    /** Device total RAM in bytes, or null when unavailable (used only by the new high-resolution option policy). */
    fun deviceTotalMemBytes(): Long? = null
}

internal class AndroidExportEnvironment(context: Context) : ExportEnvironment {
    private val appContext = context.applicationContext

    override val workDir: File = File(appContext.cacheDir, "export-tmp")
    override val clock: () -> Long = { System.currentTimeMillis() }
    override val newId: () -> String = { UUID.randomUUID().toString() }
    override val supportsGallery: Boolean = Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q

    override fun deviceTotalMemBytes(): Long? = try {
        val activityManager = appContext.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
        if (activityManager == null) {
            null
        } else {
            val info = ActivityManager.MemoryInfo()
            activityManager.getMemoryInfo(info)
            info.totalMem.takeIf { it > 0L }
        }
    } catch (_: Throwable) {
        null
    }

    private val pendingUriDeleter = PendingUriDeleteRouter(
        deleteSafDocument = { uri ->
            try {
                DocumentsContract.deleteDocument(appContext.contentResolver, Uri.parse(uri))
            } catch (_: Throwable) {
                // Startup recovery is best-effort; a stale document must never crash the app.
                false
            }
        },
        deleteMediaRow = { uri ->
            try {
                appContext.contentResolver.delete(Uri.parse(uri), null, null) > 0
            } catch (_: Throwable) {
                false
            }
        },
    )

    override fun createOutput(width: Int, height: Int): ExportOutput {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        return AndroidExportOutput(bitmap)
    }

    override fun createRenderer(params: RenderParams): ExportRenderer = AndroidExportRenderer()

    override fun createPublisher(target: ExportTarget): ExportPublisher = when (target) {
        ExportTarget.Gallery -> {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                GalleryPublisher(appContext.contentResolver)
            } else {
                throw ExportFailureException(ExportErrorCode.SAVE_FAILED, "gallery_unsupported")
            }
        }
        is ExportTarget.Document -> DocumentPublisher(
            AndroidSafDocumentAccess(appContext.contentResolver, Uri.parse(target.documentUri)),
            target.documentUri,
        )
    }

    override fun deletePendingUri(uri: String) {
        pendingUriDeleter.delete(uri)
    }
}
