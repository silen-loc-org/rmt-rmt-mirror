import java.io.ByteArrayInputStream
import java.io.InputStream
import java.io.StringReader

fun first(text: String): Int = StringReader(text).use { it.read() }

fun readAll(stream: InputStream): String = stream.use { it.readBytes().size.toString() }

fun main() {
    println(first("a"))
    println(readAll(ByteArrayInputStream(byteArrayOf(1, 2))))
}
