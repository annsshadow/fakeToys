package com.faketoys.photomosaic.platform

import android.app.ActivityManager
import android.content.Context
import com.faketoys.photomosaic.contract.DeviceProfile
import com.faketoys.photomosaic.contract.DeviceProfileProvider

/** Real platform implementation of the device memory profile used by export tier policy. */
class AndroidDeviceProfileProvider(context: Context) : DeviceProfileProvider {
    private val appContext: Context = context.applicationContext

    override fun current(): DeviceProfile {
        val activityManager = appContext.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val memoryClassMiB = activityManager.memoryClass
        val maxHeapMiB = (Runtime.getRuntime().maxMemory() / (1024L * 1024L)).toInt()
        return DeviceProfile(
            memoryClassMiB = memoryClassMiB,
            maxHeapMiB = maxHeapMiB,
            isLowRam = activityManager.isLowRamDevice,
        )
    }
}
