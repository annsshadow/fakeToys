package com.faketoys.photomosaic.contract

// Frozen v1.0 implementation. See docs/work/photomosaic/engineering-contract.md section 4.7.

object ExportTierPolicy {
    /** 降序：最高可用档在前。 */
    fun availableTiers(profile: DeviceProfile): List<ExportTier> {
        val tiers = ArrayList<ExportTier>(3)
        if (!profile.isLowRam && profile.memoryClassMiB >= 256 && profile.maxHeapMiB >= 256) tiers += ExportTier.HIGH
        if (!profile.isLowRam && profile.memoryClassMiB >= 192 && profile.maxHeapMiB >= 192) tiers += ExportTier.BALANCED
        tiers += ExportTier.MEMORY_SAVER
        return tiers
    }

    fun defaultTier(profile: DeviceProfile): ExportTier = availableTiers(profile).first()

    /** 从请求档位开始向下的可尝试序列（若请求档位本机不可用，从 ≤ 它的最高可用档开始）。 */
    fun attemptTiers(profile: DeviceProfile, requested: ExportTier): List<ExportTier> =
        availableTiers(profile).filter { it.longEdge <= requested.longEdge }

    fun dimensions(frame: FrameRatio, tier: ExportTier): PixelSize {
        val longEdge = tier.longEdge
        return if (frame.widthRatio >= frame.heightRatio) {
            PixelSize(longEdge, Math.round(longEdge.toDouble() * frame.heightRatio / frame.widthRatio).toInt())
        } else {
            PixelSize(Math.round(longEdge.toDouble() * frame.widthRatio / frame.heightRatio).toInt(), longEdge)
        }
    }
}
