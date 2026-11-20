object Caching {
    fun make(response: String): String {
        fun header(response: String, name: String, producer: () -> String) = response + name + producer()

        fun both(response: String) = header(response, "Cache") { "x" }

        return both(response)
    }
}

fun main() {
    println(Caching.make("r"))
}
