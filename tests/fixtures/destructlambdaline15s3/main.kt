data class Box(val a: String, val b: String, val n: Int?)

fun parse(s: String): Box = Box(s, s, s.length)

fun split(s: String): Box = parse(s).let { (a, b, n) ->
    Box(b, a, n)
}

fun same(s: String): String = parse(s).let { (a, b) -> a + b }

fun main() {
    println(split("x"))
    println(same("y"))
}
