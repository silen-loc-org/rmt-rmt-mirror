interface Filter

object Caching {
    object Response {
        private abstract class CacheFilter(private val predicate: (Int) -> Boolean) : Filter {
            abstract fun headersFor(response: Int): String

            fun apply(value: Int): String = if (predicate(value)) headersFor(value) else "none"
        }

        object NoCache {
            operator fun invoke(predicate: (Int) -> Boolean = { it < 400 }): Filter =
                object : CacheFilter(predicate) {
                    override fun headersFor(response: Int) = "no-cache $response"
                }
        }
    }
}

fun main() {
    println(Caching.Response.NoCache() != null)
}
