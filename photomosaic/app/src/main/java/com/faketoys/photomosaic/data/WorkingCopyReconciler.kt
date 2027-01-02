package com.faketoys.photomosaic.data

import java.io.File
import java.nio.file.Files

/**
 * Pure filesystem reconciliation for working copies. Delete failures are reported as false and leave
 * the entry in place so a later startup scan can retry. Symlinks are never followed.
 */
internal object WorkingCopyReconciler {
    fun reconcile(
        root: File,
        validPhotosByProject: Map<String, Set<String>>,
        deleteAction: (File) -> Boolean = { it.delete() },
    ): Boolean {
        if (!root.exists()) return true
        val entries = root.listFiles()?.sortedBy { it.name } ?: return false
        var allOk = true
        for (entry in entries) {
            val isRealDirectory = entry.isDirectory && !isSymlink(entry)
            val validProjectIds = if (isRealDirectory) validPhotosByProject[entry.name] else null
            if (validProjectIds != null) {
                val children = entry.listFiles()?.sortedBy { it.name }
                if (children == null) {
                    allOk = false
                    continue
                }
                for (child in children) {
                    val photoId = if (!child.isDirectory && !isSymlink(child)) {
                        WorkingCopyPaths.photoIdFromRecoveryName(child.name)
                    } else {
                        null
                    }
                    if (photoId != null && photoId in validProjectIds) continue
                    if (!deleteTree(child, deleteAction)) allOk = false
                }
            } else if (!deleteTree(entry, deleteAction)) {
                allOk = false
            }
        }
        return allOk
    }

    fun deleteAll(root: File, deleteAction: (File) -> Boolean = { it.delete() }): Boolean =
        deleteTree(root, deleteAction)

    fun deleteTree(file: File, deleteAction: (File) -> Boolean = { it.delete() }): Boolean {
        var ok = true
        if (file.isDirectory && !isSymlink(file)) {
            val children = file.listFiles()
            if (children == null) return false
            for (child in children) {
                if (!deleteTree(child, deleteAction)) ok = false
            }
        }
        if (ok) ok = safeDelete(file, deleteAction)
        return ok
    }

    fun isExistingLink(file: File): Boolean = try {
        file.exists() || Files.isSymbolicLink(file.toPath())
    } catch (_: Throwable) {
        false
    }

    private fun safeDelete(file: File, deleteAction: (File) -> Boolean): Boolean {
        if (!file.exists() && !isSymlink(file)) return true
        return try {
            deleteAction(file)
        } catch (_: Throwable) {
            false
        }
    }

    private fun isSymlink(file: File): Boolean = try {
        Files.isSymbolicLink(file.toPath())
    } catch (_: Throwable) {
        false
    }
}
