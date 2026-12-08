import java.util.concurrent.atomic.AtomicReference

class Holder {
    private val stored = AtomicReference<String>(null)

    fun make(s: String): String = s.also(stored::set)
}

fun main() {
    println(Holder().make("a"))
}
