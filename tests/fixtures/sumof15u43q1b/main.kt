fun f(x: Int): Int = x + 1

fun c1(text: String, items: List<Int>): String {
    return text + items.sumOf { it }.toString()
}

fun c2(text: String, items: List<Int>): String {
    return text + items.sumOf { it } + "x"
}

fun t1(a: String, items: List<Int>): String {
    return "$a${items.sumOf { it }}"
}

fun t2(items: List<Int>): String {
    return "n=${items.map { it }.size}"
}

fun t3(a: String, items: List<Int>): String {
    return "a" + f(items.count { it > 1 }).toString()
}

fun t4(a: String, items: List<Int>): String {
    return "$a ${items.sumOf { it }} end"
}

fun t5(a: String, items: List<Int>): String {
    val s = "$a${items.sumOf { it }}"
    return s
}

fun c3(text: String, items: List<Int>): String = text + items.count { it > 0 }.toString()

fun main() {
    println(c1("a", listOf(1, 2)))
    println(c2("a", listOf(1, 2)))
    println(t1("a", listOf(1, 2)))
    println(t2(listOf(1, 2)))
    println(t3("a", listOf(1, 2)))
    println(t4("a", listOf(1, 2)))
    println(t5("a", listOf(1, 2)))
    println(c3("a", listOf(1, 2)))
}
