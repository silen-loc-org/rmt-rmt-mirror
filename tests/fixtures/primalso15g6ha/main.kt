class Counter(private val delegate: java.io.InputStream) {
    private var count = 0L

    fun read(): Int = delegate.read().also { if (it != -1) increment(1) }

    fun read(b: ByteArray, off: Int, len: Int): Int = delegate.read(b, off, len).also { if (it != -1) increment(it) }

    private fun increment(n: Int) {
        count += n
    }

    fun total() = count
}

fun main() {
    val c = Counter("abc".byteInputStream())
    println(c.read())
    println(c.read(ByteArray(4), 0, 4))
    println(c.total())
}
