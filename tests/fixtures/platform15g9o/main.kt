import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

object Hex {
    fun hex(bytes: ByteArray): String = bytes.size.toString()
}

object Sha {
    fun hash(payload: ByteArray): String = Hex.hex(MessageDigest.getInstance("SHA-256").digest(payload))

    fun hmac(key: ByteArray, data: String): ByteArray = Mac.getInstance("HmacSHA256").run {
        init(SecretKeySpec(key, "HmacSHA256"))
        doFinal(data.toByteArray(Charsets.UTF_8))
    }
}

class Store {
    private val storage = ConcurrentHashMap<String, String>()

    fun all(): List<String> = storage.values.toList()

    fun keys(): List<String> = storage.keys.toList()
}

fun main() {
    println(Sha.hash(byteArrayOf(1)))
    println(Sha.hmac(byteArrayOf(1), "x").size)
    println(Store().all() + Store().keys())
}
