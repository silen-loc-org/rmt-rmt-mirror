import java.io.InputStream
import java.nio.ByteBuffer

fun bytes(buffer: ByteBuffer): InputStream = buffer.array().inputStream()

fun copy(buffer: ByteBuffer): Int {
    val stream = buffer.array().inputStream()
    return stream.available()
}
