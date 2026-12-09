fun fromHeader(s: String) =
    s.split(",")
        .map(String::trim)
        .map { part ->
            val subparts = part.split(";")
            val params = subparts.drop(1)
                .map { str -> str.split("=", limit = 2) }
                .associate { kv -> kv.first() to kv.last() }
            params
        }

fun main() {
    println(fromHeader("a;q=0.5, b"))
}
