object Caching {
    fun make(predicate: Int, timings: Int): String {
        fun header(response: String, name: String, producer: () -> String) = response + name + producer()

        fun both(response: String) = header(response, "Cache") { "x$predicate$timings" }

        return both("r")
    }
}

fun main() {
    println(Caching.make(3, 2))
}
