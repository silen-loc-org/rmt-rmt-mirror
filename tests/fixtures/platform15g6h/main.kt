import java.nio.ByteBuffer

fun ByteBuffer.empty(): Boolean = array().isEmpty()

fun check(buffer: ByteBuffer): Boolean = buffer.empty()

fun main() {
    println(check(ByteBuffer.wrap(ByteArray(0))))
}
