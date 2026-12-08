import java.util.concurrent.atomic.AtomicReference

class Box(val s: String)

class Holder<T>(val source: () -> Box?) {
    private val stored = AtomicReference<Box>(null)

    fun r(): Box = synchronized(this) {
        try {
            val current = stored.get()
            current ?: source()!!
        } finally {
            stored.set(null)
        }
    }
}

fun main() {
    println(Holder<String> { Box("x") }.r().s)
}
