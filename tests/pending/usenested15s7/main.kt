import java.io.ByteArrayInputStream
import java.io.InputStream
import java.net.URLConnection

fun copy(input: InputStream, connection: URLConnection) {
    input.use { i -> connection.getOutputStream().use { i.copyTo(it) } }
}

fun main() {
    println(ByteArrayInputStream(ByteArray(1)).available())
}
