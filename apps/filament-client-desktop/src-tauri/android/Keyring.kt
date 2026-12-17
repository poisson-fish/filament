// JNI class and method names are defined by android-native-keyring-store 1.0.0.
package io.crates.keyring

import android.content.Context
import androidx.annotation.Keep

@Keep
class Keyring private constructor() {
    @Keep
    companion object {
        init {
            // The store is linked into the host. Loading a separate library
            // would initialize a different instance of ndk-context.
            System.loadLibrary("filament_client_desktop_security")
        }

        external fun initializeNdkContext(context: Context)
    }
}
