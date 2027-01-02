package com.faketoys.photomosaic.data

import java.io.File

/** Pure path rules shared by the working-copy store, importer and recovery scanner (AC-F04/F17/F18). */
internal object WorkingCopyPaths {
    const val WORKING_DIR_NAME = "working"
    const val JPEG_SUFFIX = ".jpg"
    const val PART_SUFFIX = ".part"

    val ID_REGEX = Regex("^[0-9a-fA-F-]{1,64}$")

    // 32-36 hex UUID chars, canonical hyphenated or compact, followed by .jpg.
    val RECOVERY_PHOTO_FILE_REGEX = Regex(
        "^(?:[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}|[0-9a-fA-F]{32})\\.jpg$",
    )

    fun workingRoot(noBackupFilesDir: File): File = File(noBackupFilesDir, WORKING_DIR_NAME)

    fun projectDir(root: File, projectId: String): File {
        requireId(projectId, "projectId")
        val dir = File(root, projectId)
        val canonicalRoot = root.canonicalFile
        require(dir.canonicalFile.parentFile == canonicalRoot) { "projectDir escapes working root" }
        return dir
    }

    fun fileFor(root: File, projectId: String, photoId: String): File {
        requireId(photoId, "photoId")
        val dir = projectDir(root, projectId)
        val candidate = File(dir, "$photoId$JPEG_SUFFIX")
        val canonicalCandidate = candidate.canonicalFile
        val canonicalDir = dir.canonicalFile
        require(canonicalCandidate.parentFile == canonicalDir && canonicalDir.parentFile == root.canonicalFile) {
            "working copy path escapes working root"
        }
        return candidate
    }

    fun partFileFor(finalFile: File): File = File(finalFile.parentFile, finalFile.name + PART_SUFFIX)

    fun photoIdFromRecoveryName(fileName: String): String? {
        if (!RECOVERY_PHOTO_FILE_REGEX.matches(fileName)) return null
        return fileName.removeSuffix(JPEG_SUFFIX)
    }

    fun requireId(value: String, name: String) {
        require(ID_REGEX.matches(value)) { "$name must match ^[0-9a-fA-F-]{1,64}$" }
    }
}
