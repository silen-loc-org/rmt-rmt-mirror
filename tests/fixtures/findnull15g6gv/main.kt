fun pick(xs: List<String>, s: String) = when {
    xs.find { it.contains("idea", true) } != null -> s
    else -> "no"
}

fun main() {
    println(pick(listOf("x-idea"), "yes"))
}
