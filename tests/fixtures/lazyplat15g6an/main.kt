import java.nio.ByteBuffer

class Holder(val bytes: ByteArray) {
    val buffer: ByteBuffer by lazy { ByteBuffer.wrap(bytes) }
    val text: String by lazy { buffer.limit().toString() }
}

fun main() {
    println(Holder(byteArrayOf(1, 2)).buffer.limit())
    println(Holder(byteArrayOf(1)).text)
}
