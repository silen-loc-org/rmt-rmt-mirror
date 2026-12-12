class Box(val value: Int, val rest: Int)

fun p5(s: String, e: Int): Box = Box(s.substring(1).toInt(), e)

fun q1(s: String): Int {
    return s.substring(1).toInt() + 1
}

fun q5(s: String): Int = s.substring(1).toInt().plus(1)

fun main() {
    println(p5("12", 2).value)
    println(q1("12"))
    println(q5("12"))
}
