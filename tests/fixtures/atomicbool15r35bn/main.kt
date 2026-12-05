import java.util.concurrent.atomic.AtomicReference

class Guard {
    private val refreshing = AtomicReference(false)

    fun check(soon: Boolean): Boolean {
        val already = refreshing.get()
        return (!soon || already) && !soon
    }

    fun mark() = refreshing.set(true)
}

fun main() {
    val g = Guard()
    println(g.check(false))
    g.mark()
    println(g.check(true))
}
