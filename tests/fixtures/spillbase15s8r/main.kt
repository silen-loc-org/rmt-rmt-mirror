typealias HeaderParams = Map<String, String>
data class Weighted<T>(val range: T, val priority: Double)
data class PriorityList<T>(val ranges: List<Weighted<T>>) {
    companion object
}

fun <T> PriorityList.Companion.fromHeader(s: String, parseValue: (String, HeaderParams) -> T) =
    s.split(",")
        .map(String::trim)
        .map { part ->
            val subparts = part.split(";").map(String::trim)
            val params = subparts.map { str -> str }
            Weighted(range = parseValue(subparts.first(), mapOf()), priority = 1.0)
        }
        .let(::PriorityList)

fun main() {
    println(PriorityList.Companion.fromHeader("a;q=0.5, b", { s, p -> s + p.size }).ranges)
}
