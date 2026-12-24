// How the token is kept (WPM-R281, WPM-D227, WPM-T794). Robolectric has no Android Keystore, so a stand-in with the same name keeps the
// keys in memory: what is checked is the file, and what happens when the key or the file is gone. Not the device's own Keystore.
package io.github.workforceplanningmanagement.mobile

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.security.Key
import java.security.KeyStoreSpi
import java.security.Provider
import java.security.ProviderException
import java.security.SecureRandom
import java.security.Security
import java.security.cert.Certificate
import java.security.spec.AlgorithmParameterSpec
import java.util.Collections
import java.util.Date
import java.util.Enumeration
import javax.crypto.KeyGeneratorSpi
import javax.crypto.SecretKey
import javax.crypto.spec.SecretKeySpec

/** The stand-in's keys, and whether the device refuses to make one. */
private object Keys {
    val held = mutableMapOf<String, Key>()
    var refuses = false
    var asked: KeyGenParameterSpec? = null
}

class FakeKeyStore : KeyStoreSpi() {
    override fun engineGetKey(alias: String, password: CharArray?): Key? = Keys.held[alias]
    override fun engineDeleteEntry(alias: String) { Keys.held.remove(alias) }
    override fun engineLoad(stream: InputStream?, password: CharArray?) = Unit
    override fun engineContainsAlias(alias: String) = alias in Keys.held
    override fun engineIsKeyEntry(alias: String) = alias in Keys.held
    override fun engineSize() = Keys.held.size
    override fun engineAliases(): Enumeration<String> = Collections.enumeration(Keys.held.keys)
    override fun engineGetCertificateChain(alias: String): Array<Certificate>? = null
    override fun engineGetCertificate(alias: String): Certificate? = null
    override fun engineGetCreationDate(alias: String): Date? = null
    override fun engineIsCertificateEntry(alias: String) = false
    override fun engineGetCertificateAlias(cert: Certificate?): String? = null
    override fun engineStore(stream: OutputStream?, password: CharArray?) = Unit
    override fun engineSetKeyEntry(alias: String, key: Key, password: CharArray?, chain: Array<Certificate>?) = Unit
    override fun engineSetKeyEntry(alias: String, key: ByteArray?, chain: Array<Certificate>?) = Unit
    override fun engineSetCertificateEntry(alias: String, cert: Certificate?) = Unit
}

class FakeKeyGenerator : KeyGeneratorSpi() {
    override fun engineInit(params: AlgorithmParameterSpec, random: SecureRandom?) { Keys.asked = params as KeyGenParameterSpec }
    override fun engineInit(random: SecureRandom?) = Unit
    override fun engineInit(keysize: Int, random: SecureRandom?) = Unit
    override fun engineGenerateKey(): SecretKey {
        if (Keys.refuses) throw ProviderException("no key")
        val spec = Keys.asked!!
        return SecretKeySpec(ByteArray(spec.keySize / 8).also { SecureRandom().nextBytes(it) }, "AES").also { Keys.held[spec.keystoreAlias] = it }
    }
}

@Suppress("DEPRECATION")
private class FakeProvider : Provider("AndroidKeyStore", 1.0, "a stand-in") {
    init {
        put("KeyStore.AndroidKeyStore", FakeKeyStore::class.java.name)
        put("KeyGenerator.AES", FakeKeyGenerator::class.java.name)
    }
}

@RunWith(RobolectricTestRunner::class)
class KeystoreTokenStoreTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val file = File(context.noBackupFilesDir, "token.bin")
    private val store = KeystoreTokenStore(context)

    @Before fun aFreshDevice() {
        Keys.held.clear()
        Keys.refuses = false
        Keys.asked = null
        Security.removeProvider("AndroidKeyStore")
        Security.addProvider(FakeProvider())
    }

    @After fun removeTheStandIn() = Security.removeProvider("AndroidKeyStore")

    @Test fun theTokenComesBackAndIsNotReadableInTheFile() {
        assertNull("nothing kept yet", store.load())
        assertTrue(store.save("v4.public.token"))
        assertEquals("v4.public.token", KeystoreTokenStore(context).load())
        assertFalse(file.readBytes().toString(Charsets.ISO_8859_1).contains("token"))
        assertEquals(256, Keys.asked!!.keySize)
        val first = file.readBytes()
        assertTrue(store.save("v4.public.token"))
        assertFalse("the same token is never written the same way twice", first.contentEquals(file.readBytes()))
    }

    @Test fun signingOutRemovesIt() {
        store.save("t")
        store.clear()
        assertNull(store.load())
        assertFalse(file.exists())
    }

    @Test fun aFileThatCannotBeReadIsRemovedAndThePersonSignsInAgain() {
        val spoiled = listOf<() -> Unit>(
            { file.writeBytes(file.readBytes().also { it[it.size - 1] = (it[it.size - 1] + 1).toByte() }) },
            { file.writeBytes(byteArrayOf(1, 2, 3)) },
            { Keys.held.clear() },
        )
        for (spoil in spoiled) {
            assertTrue(store.save("t"))
            spoil()
            assertNull(store.load())
            assertFalse(file.exists())
        }
    }

    @Test fun aKeyTheDeviceNoLongerHonoursIsReplacedOnce() {
        store.save("old")
        val alias = Keys.held.keys.single()
        Keys.held[alias] = SecretKeySpec(ByteArray(5), "AES")
        assertTrue(store.save("new"))
        assertEquals("new", store.load())
    }

    @Test fun aDeviceThatCannotKeepItSaysSoAndKeepsNothing() {
        Keys.refuses = true
        assertFalse(store.save("t"))
        assertFalse(file.exists())
        assertNull(store.load())
    }

    @Test fun theAddressIsKeptUntilItIsCleared() {
        val address = PreferencesAddressStore(context)
        assertNull(address.load())
        address.save("https://wpm.example.org")
        assertEquals("https://wpm.example.org", PreferencesAddressStore(context).load())
        address.clear()
        assertNull(address.load())
    }
}
