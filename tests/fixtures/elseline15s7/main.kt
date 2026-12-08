import java.io.InputStream
import java.nio.ByteBuffer

class Body(val payload: ByteBuffer, val stream: InputStream)

fun content(body: Body): InputStream {
    val content = if (body.stream.available() == 0) body.payload.array().inputStream() else body.stream
    return content
}

fun bytes(buffer: ByteBuffer): InputStream = buffer.array().inputStream()
