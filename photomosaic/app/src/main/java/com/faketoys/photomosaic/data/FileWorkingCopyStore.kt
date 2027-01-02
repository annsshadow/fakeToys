package com.faketoys.photomosaic.data

import android.content.Context
import com.faketoys.photomosaic.contract.WorkingCopyStore
import java.io.File
import java.io.IOException

/**
 * App-private JPEG working copies under `<noBackupFilesDir>/working/<projectId>/<photoId>.jpg`.
 * Deletions remove both the final file and any `.jpg.part` sibling; a failed delete throws so the
 * caller can leave the orphan for startup reconciliation.
 */
class FileWorkingCopyStore(context: Context) : WorkingCopyStore {
    private val workingRoot: File = WorkingCopyPaths.workingRoot(context.applicationContext.noBackupFilesDir)

    override fun projectDir(projectId: String): File = WorkingCopyPaths.projectDir(workingRoot, projectId)

    override fun fileFor(projectId: String, photoId: String): File =
        WorkingCopyPaths.fileFor(workingRoot, projectId, photoId)

    override suspend fun deletePhoto(projectId: String, photoId: String) {
        val finalFile = fileFor(projectId, photoId)
        val partFile = WorkingCopyPaths.partFileFor(finalFile)
        var failed = false
        for (candidate in listOf(finalFile, partFile)) {
            if ((candidate.exists() || WorkingCopyReconciler.isExistingLink(candidate)) && !candidate.delete()) {
                failed = true
            }
        }
        if (failed) throw IOException("Failed to delete one or more working-copy files")
    }

    override suspend fun deleteProject(projectId: String) {
        val dir = projectDir(projectId)
        if ((dir.exists() || WorkingCopyReconciler.isExistingLink(dir)) && !WorkingCopyReconciler.deleteTree(dir)) {
            throw IOException("Failed to delete working-copy project directory")
        }
    }

    /**
     * Deletes orphans below the working root, keeping only files of surviving rows. A delete failure
     * is swallowed here and retried by the next startup reconciliation.
     */
    internal fun reconcile(validPhotosByProject: Map<String, Set<String>>): Boolean =
        WorkingCopyReconciler.reconcile(workingRoot, validPhotosByProject)

    internal fun deleteAllWorkingCopies(): Boolean =
        WorkingCopyReconciler.deleteAll(workingRoot)
}
