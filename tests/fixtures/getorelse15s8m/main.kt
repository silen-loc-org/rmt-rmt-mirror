data class Weighted<T>(val range: T, val priority: Double)

fun <T> fromHeader(s: String, parseValue: (String, Map<String, String>) -> T) =
    s.split(',')
        .map(String::trim)
        .map { part ->
            val subparts = part.split(";").map(String::trim)
            val params = subparts.drop(1)
                .map { str -> str.split("=", limit = 2).map(String::trim) }
                .associate { kv -> kv.first() to kv.getOrElse(1, { "" }) }
            Weighted(
                range = parseValue(subparts.first(), params - "q"),
                priority = params["q"]?.toDouble() ?: 1.0
            )
        }

fun main() {
    println(fromHeader("a;q=0.5;x, b") { s, p -> s + p.size })
}
