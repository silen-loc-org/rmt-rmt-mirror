class Probe {
    fun starts(s: String, values: List<String>): List<Boolean> = values.map(s::startsWith)
    fun plus(values: List<String>): List<String> = values.map("x"::plus)
}

fun main() {
    println(Probe().starts("ab", listOf("abc", "zz")))
    println(Probe().plus(listOf("y")))
}
