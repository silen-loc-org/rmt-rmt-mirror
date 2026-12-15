// Inline calls as operands of a string concatenation and of a template, on the same line as the template.
fun f(x: Int): Int = x + 1

fun c1(text: String, items: List<Int>): String {
    return text + items.sumOf { it }.toString()
}

fun t1(a: String, items: List<Int>): String {
    return "$a${items.sumOf { it }}"
}

fun t4(a: String, items: List<Int>): String {
    return "$a ${items.sumOf { it }} end"
}

fun t3(a: String, items: List<Int>): String {
    return "a" + f(items.count { it > 1 }).toString()
}

class Box(val items: List<Int>) {
    fun show(text: String): String = "$text=${items.sumOf { it * 2 }}"
}

fun main() {
    println(c1("a", listOf(1, 2)))
    println(t1("a", listOf(1, 2)))
    println(t4("a", listOf(1, 2)))
    println(t3("a", listOf(1, 2)))
    println(Box(listOf(3, 4)).show("b"))
}
