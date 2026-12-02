class Box(val s: String)

fun wrap(s: String, b: Box): Any = Box(s + b.s)

fun run1(f: () -> Any): Any = f()

fun destructured(xs: List<Pair<String, Int>>, names: Array<String>): List<Pair<String, Int>> =
    xs.filter { (key, _) -> names.contains(key) }

fun destructuredLambda(xs: List<Pair<String, Int>>): List<String> {
    val h: (Pair<String, Int>) -> String = { (a, b) ->
        a + b
    }
    return xs.map(h)
}

fun applyReturned(x: String, end: (String, Box) -> Unit): Any {
    val b = Box(x)
    return wrap(x, b)
        .apply { end(x, b) }
}

fun applyStored(x: String, end: (String, Box) -> Unit): Any {
    val b = Box(x)
    val r = wrap(x, b)
        .apply { end(x, b) }
    return r
}

fun applyInLambda(x: String, end: (String, Box) -> Unit): Any = run1 {
    val b = Box(x)
    wrap(x, b)
        .apply { end(x, b) }
}

fun chained(x: String): Any {
    val b = Box(x)
    val r = wrap(x, b)
        .toString()
    return r
}

fun nextLine(x: String): Any {
    val r =
        wrap(x, Box(x))
    return r
}

fun splitArguments(x: String): Any {
    val r = wrap(
        x, Box(x))
    return r
}

fun main() {
    println(destructured(listOf("a" to 1), arrayOf("a")))
    println(destructuredLambda(listOf("a" to 1)))
    println(applyReturned("a") { _, _ -> })
    println(applyStored("a") { _, _ -> })
    println(applyInLambda("a") { _, _ -> })
    println(chained("a"))
    println(nextLine("a"))
    println(splitArguments("a"))
}
