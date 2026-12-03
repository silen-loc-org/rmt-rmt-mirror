import java.io.ByteArrayOutputStream
import java.io.ByteArrayInputStream
class Payload(val payload: ByteArray)

fun Payload.gzippedish(level: Int): Int = ByteArrayOutputStream().run {
    ByteArrayInputStream(payload).use { it.read() }
    write(level)
    size()
}

fun Payload.plain(level: Int): Int = ByteArrayOutputStream().run {
    ByteArrayInputStream(payload).use { it.read() }
    level
}

fun main() {
    println(Payload(byteArrayOf(1)).gzippedish(2))
    println(Payload(byteArrayOf(1)).plain(3))
}
