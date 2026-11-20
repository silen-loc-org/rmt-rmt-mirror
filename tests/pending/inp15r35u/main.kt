import java.io.InputStream

internal class Counting(private val source: InputStream, private val limit: Int) : InputStream() {
    companion object {
        private const val MAGIC = 0x8b1f
    }

    override fun read(): Int = if (limit > 0) MAGIC + source.read() else -1
}

fun main() {
    println(Counting("ab".byteInputStream(), 1).read())
}
