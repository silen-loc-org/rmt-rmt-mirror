fun retChar(c: Char): Char = c

fun main() {
    val a = 5
    println(a.run { this + 1 })
    val s = a.run { this + 100 }
    println(s)
    println(retChar('a'))
    val t = a.run { this + 2 }
    println(t)
    val q = a.run { this + 1 }
    val r = a.run { this + 100 }
    println(q + r)
}
