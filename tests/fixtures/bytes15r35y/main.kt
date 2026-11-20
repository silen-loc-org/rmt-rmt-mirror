val HEADER = byteArrayOf(0x1f, 0x8b.toByte(), 8)

fun magic(size: Int): ByteArray = byteArrayOf(size.toByte(), 2, 3)

fun main() {
    println(HEADER.size)
    println(magic(4).size)
}
