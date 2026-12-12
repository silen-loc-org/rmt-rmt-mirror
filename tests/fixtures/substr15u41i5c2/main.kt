class Box(val value: Int, val rest: Int)

fun p5(s: String, e: Int): Box = Box(s.substring(1).toInt(), e)

fun p6(s: String, e: Int): Box = Box(e, s.substring(1).toInt())

fun p7(s: String): Box {
    return Box(s.substring(1).toInt(), 2)
}

fun q1(s: String): Int {
    return s.substring(1).toInt() + 1
}

fun q2(s: String): Int = 1 + s.substring(1).toInt()

fun q5(s: String): Int = s.substring(1).toInt().plus(1)

fun q6(s: String): Int {
    return s.substring(1).toInt().plus(1)
}

fun q7(s: String): Int {
    val x = 1 + s.substring(1).toInt()
    return x
}

fun q8(s: String) {
    println(s.substring(1).toInt() + 1)
}

fun q9(s: String): Int = s.substring(1).toInt()

fun main() {
    println(p5("12", 2).value)
    println(p6("12", 2).rest)
    println(p7("12").value)
    println(q1("12"))
    println(q2("12"))
    println(q5("12"))
    println(q6("12"))
    println(q7("12"))
    q8("12")
    println(q9("12"))
}
