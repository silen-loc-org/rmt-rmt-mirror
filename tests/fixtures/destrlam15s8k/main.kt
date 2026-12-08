fun rangeToHeader(value: String): Pair<String, String> = Pair(value, "p")

fun toHeader(ranges: List<Pair<String, Double>>): String =
    ranges.joinToString(separator = ",") { (value, q) ->
        val (token, params) = rangeToHeader(value)
        token + params + (if (q == 1.0) "" else ";q=$q")
    }

fun plain(ranges: List<String>): String =
    ranges.joinToString(separator = ",") { s ->
        val t = s.trim()
        t + "!"
    }

fun main() {
    println(toHeader(listOf(Pair("x", 1.0), Pair("y", 0.5))))
    println(plain(listOf(" a ", "b")))
}
