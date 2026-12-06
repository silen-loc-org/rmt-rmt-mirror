data class Match<R>(val priority: Int, private val handler: (String) -> R) :
    Comparable<Match<R>>, (String) -> R by handler {
    override fun compareTo(other: Match<R>) = priority.compareTo(other.priority)
}

class Handler<R>(val routes: List<Match<R>>) {
    fun invoke(request: String) = match(request)(request)

    fun match(request: String): Match<R> {
        val best = routes.minOf { it }
        return best
    }

    fun first(request: String) = routes.minOf { it }
}

fun main() {
    val h = Handler(listOf(Match(2) { it.length }, Match(1) { it.length * 2 }))
    println(h.invoke("ab"))
}
