fun pick(n: Int) {
    val y = when (n) { 1 -> { Unit }; else -> { println(n) } }
    println(y)
}

fun pickCond(c: Boolean) {
    val y = when { c -> { Unit }; else -> { println(1) } }
    println(y)
}

fun pickIs(a: Any) {
    val y = when (a) { is String -> { Unit }; else -> { println(a) } }
    println(y)
}

fun pickPlain(n: Int) {
    val y = when (n) { 1 -> Unit; else -> println(n) }
    println(y)
}

fun pickStatement(n: Int) {
    when (n) { 1 -> { Unit }; else -> { println(n) } }
    println(n)
}

fun each(routes: List<Int>) {
    routes.forEach { n ->
        when (n) { 1 -> { Unit }; else -> { println(n) } }
    }
}

fun main() {
    pick(1)
    pick(2)
    pickCond(true)
    pickCond(false)
    pickIs("s")
    pickIs(3)
    pickPlain(1)
    pickPlain(4)
    pickStatement(1)
    pickStatement(5)
    each(listOf(1, 2))
}
