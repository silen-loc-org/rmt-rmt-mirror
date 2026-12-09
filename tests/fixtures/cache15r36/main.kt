typealias HttpHandler = (String) -> String
typealias Filter = (HttpHandler) -> HttpHandler

object CachingFilters {
    private class Cache(val name: String) {
        fun wrap(): Filter = { next -> { req -> next(req) + name } }
    }

    fun build(name: String): Filter = Cache(name).wrap()

    fun total(pairs: List<Pair<String, Int>>): Int = pairs.fold(0) { acc, (_, v) -> acc + v }
}

fun main() {
    println(CachingFilters.build("!")({ it + "?" })("x"))
    println(CachingFilters.total(listOf(Pair("a", 1))))
}
