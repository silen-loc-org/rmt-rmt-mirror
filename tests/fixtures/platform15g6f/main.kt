import java.nio.ByteBuffer

fun ByteArray.size2(): Int = size

fun ByteBuffer.count(): Int = array().size2()

fun check(buffer: ByteBuffer): Int = buffer.count()

fun main() {
    println(check(ByteBuffer.wrap(ByteArray(2))))
}
