import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

fun hmac(key: ByteArray, data: String): ByteArray = Mac.getInstance("HmacSHA256").run {
    init(SecretKeySpec(key, "HmacSHA256"))
    doFinal(data.toByteArray(Charsets.UTF_8))
}

fun main() {
    val zeros = ByteArray(3)
    val counts = IntArray(2)
    println(hmac(zeros, "a").size)
    println(counts.size + zeros.size)
}
