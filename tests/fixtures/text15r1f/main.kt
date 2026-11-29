import java.nio.ByteBuffer

fun ByteBuffer.length() = limit() - position()

fun ByteBuffer.asString(): String = String(array(), position(), length())

interface Body {
    val payload: ByteBuffer
    val text get() = payload.asString()
    val length: Long?
}

class MemoryBody(override val payload: ByteBuffer) : Body {
    override val text: String by lazy { payload.asString() }

    override val length get() = payload.length().toLong()
}

fun main() {
    println(MemoryBody(ByteBuffer.wrap("hi".toByteArray())).text)
}
