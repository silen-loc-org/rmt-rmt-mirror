import java.util.zip.Deflater

private const val MAGIC = 0x8b1f

val header = byteArrayOf(
    MAGIC.toByte(),
    (MAGIC shr 8).toByte(),
    Deflater.DEFLATED.toByte(),
    (MAGIC and 0xff).toByte(),
    (MAGIC or 1).toByte(),
    (MAGIC xor 3).toByte(),
    (1 shl 4).toByte(),
    (-1 ushr 28).toByte(),
    0
)

fun first(bytes: ByteArray): Int = bytes[0].toInt().and(0xFF)

fun at(xs: IntArray, i: Int): Int = xs[i] + 1

fun big(xs: LongArray): Long = xs[1]

fun put(bytes: ByteArray, v: Byte) {
    bytes[1] = v
}

fun name(names: Array<String>): String = names[0]

fun split(crc: Int, total: Long): ByteArray = byteArrayOf(
    (crc shr 0).toByte(),
    (crc shr 8).toByte(),
    (crc ushr 16).toByte(),
    (crc shl 2).toByte(),
    (crc and 0xff).toByte(),
    (crc or 4).toByte(),
    (crc xor 7).toByte(),
    (total shr 8).toByte(),
    (total and 0xffL).toByte(),
    (total ushr 3).toByte(),
    (total shl 1).toByte()
)

fun main() {
    println(header.size)
    println(first(byteArrayOf(-1)))
    println(split(0x12345678, 0x1234L).size)
    println(Packer(Stage.HEAD).next(1))
}

enum class Stage { HEAD, BODY }

internal class Packer(private val stage: Stage) {
    companion object {
        private const val LEVEL = 3
        private val DATA = byteArrayOf(
            (LEVEL shl 1).toByte(),
            0
        )
    }

    fun next(x: Int): Int = when (stage) {
        Stage.HEAD -> {
            val y = x + DATA.size
            if (y > 3) {
                println(y)
            }
            y
        }

        Stage.BODY -> {
            val z = x * 2
            z
        }
    }
}
