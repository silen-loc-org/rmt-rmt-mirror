package p

import java.time.Duration

class Box(val n: Int) {
    override fun toString(): String = "Box($n)"
}

fun describe(d: Duration?, s: String?, b: Box?): String {
    val a = d.toString()
    val c = s.toString()
    val e = b.toString()
    return a + c + e
}

fun main() {
    val d: Duration? = Duration.ofSeconds(5)
    println(d.toString())
    val s: String? = "x"
    println(s.toString())
    val b: Box? = Box(3)
    println(b.toString())
    println(describe(d, s, b))
}
