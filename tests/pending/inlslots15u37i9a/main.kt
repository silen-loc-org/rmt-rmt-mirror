fun a1(xs: List<Any>) {
    println(xs.filterIsInstance<String>().sumOf { it.length })
}

fun a2(xs: List<Any>) {
    val f = xs.filterIsInstance<String>()
    println(f.sumOf { it.length })
}

fun a3(xs: List<Any>) {
    println(xs.filter { it is String }.sumOf { it.hashCode() })
}

fun a4(xs: List<String>) {
    println(xs.map { it.length }.sumOf { it })
}

fun a5(xs: List<String>) {
    println(xs.filter { it.isEmpty() }.sumOf { it.length })
}

fun main() {
    a1(listOf("ab", 1))
    a2(listOf("ab", 1))
    a3(listOf("ab", 1))
    a4(listOf("ab"))
    a5(listOf("ab"))
}
